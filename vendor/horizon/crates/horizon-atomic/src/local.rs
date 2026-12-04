//! `thread_local!` for systems with few of them. Cafe OS gives a thread 16 slots, and Rust's standard library uses
//! one for every variable, so a program with more than fifteen stops. Here one table holds all of a thread's
//! values, and the table is the only thing that takes a slot.

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread::AccessError;

type Table = RefCell<Vec<Option<Rc<dyn Any>>>>;

std::thread_local! {
    static TABLE: Table = const { RefCell::new(Vec::new()) };
}

/// Like [`std::thread::LocalKey`], as far as Horizon uses it.
pub struct LocalKey<T: 'static> {
    init: fn() -> T,
    /// Where in the tables its values are, and one more; 0 until it is first used.
    place: AtomicUsize,
}

impl<T: 'static> LocalKey<T> {
    #[doc(hidden)]
    pub const fn new(init: fn() -> T) -> Self {
        Self { init, place: AtomicUsize::new(0) }
    }

    fn place(&self) -> usize {
        static TAKEN: AtomicUsize = AtomicUsize::new(0);
        let place = self.place.load(Ordering::Relaxed);
        if place != 0 {
            return place - 1;
        }
        let new = TAKEN.fetch_add(1, Ordering::Relaxed) + 1;
        // Another thread may have been faster: then its place counts, and this one stays empty.
        match self.place.compare_exchange(0, new, Ordering::Relaxed, Ordering::Relaxed) {
            Ok(_) => new - 1,
            Err(theirs) => theirs - 1,
        }
    }

    pub fn with<R>(&'static self, f: impl FnOnce(&T) -> R) -> R {
        self.try_with(f).expect("a thread-local value was used while its thread ends")
    }

    pub fn try_with<R>(&'static self, f: impl FnOnce(&T) -> R) -> Result<R, AccessError> {
        let place = self.place();
        let found = TABLE.try_with(|t| t.borrow().get(place).cloned().flatten())?;
        let value = match found {
            Some(value) => value,
            None => {
                // Not while the table is borrowed: making it may use other values.
                let value: Rc<dyn Any> = Rc::new((self.init)());
                TABLE.try_with(|t| {
                    let mut t = t.borrow_mut();
                    if t.len() <= place {
                        t.resize(place + 1, None);
                    }
                    t[place].get_or_insert(value).clone()
                })?
            }
        };
        Ok(f(value.downcast_ref().expect("every variable has its own place")))
    }
}

impl<T: 'static> LocalKey<Cell<T>> {
    pub fn set(&'static self, value: T) {
        self.with(|c| c.set(value));
    }

    pub fn get(&'static self) -> T
    where
        T: Copy,
    {
        self.with(Cell::get)
    }

    pub fn take(&'static self) -> T
    where
        T: Default,
    {
        self.with(Cell::take)
    }

    pub fn replace(&'static self, value: T) -> T {
        self.with(|c| c.replace(value))
    }
}

impl<T: 'static> LocalKey<RefCell<T>> {
    pub fn with_borrow<R>(&'static self, f: impl FnOnce(&T) -> R) -> R {
        self.with(|c| f(&c.borrow()))
    }

    pub fn with_borrow_mut<R>(&'static self, f: impl FnOnce(&mut T) -> R) -> R {
        self.with(|c| f(&mut c.borrow_mut()))
    }

    pub fn set(&'static self, value: T) {
        self.replace(value);
    }

    pub fn take(&'static self) -> T
    where
        T: Default,
    {
        self.with(RefCell::take)
    }

    pub fn replace(&'static self, value: T) -> T {
        self.with(|c| c.replace(value))
    }
}

/// [`std::thread_local!`] with all values behind one slot.
#[macro_export]
macro_rules! table_thread_local {
    () => {};
    ($(#[$a:meta])* $v:vis static $name:ident: $t:ty = const $init:block; $($rest:tt)*) => {
        $(#[$a])* $v static $name: $crate::LocalKey<$t> = $crate::LocalKey::new(|| $init);
        $crate::table_thread_local!($($rest)*);
    };
    ($(#[$a:meta])* $v:vis static $name:ident: $t:ty = const $init:block) => {
        $crate::table_thread_local!($(#[$a])* $v static $name: $t = const $init;);
    };
    ($(#[$a:meta])* $v:vis static $name:ident: $t:ty = $init:expr; $($rest:tt)*) => {
        $(#[$a])* $v static $name: $crate::LocalKey<$t> = $crate::LocalKey::new(|| $init);
        $crate::table_thread_local!($($rest)*);
    };
    ($(#[$a:meta])* $v:vis static $name:ident: $t:ty = $init:expr) => {
        $crate::table_thread_local!($(#[$a])* $v static $name: $t = $init;);
    };
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};
    use std::sync::atomic::{AtomicUsize, Ordering};

    static DROPPED: AtomicUsize = AtomicUsize::new(0);

    struct Counted(u32);
    impl Drop for Counted {
        fn drop(&mut self) {
            DROPPED.fetch_add(1, Ordering::Relaxed);
        }
    }

    crate::table_thread_local! {
        /// With a constant.
        static NUMBER: Cell<u32> = const { Cell::new(7) };
        static WORDS: RefCell<Vec<u32>> = RefCell::new(vec![NUMBER.get()]);
        pub(crate) static COUNTED: RefCell<Option<Counted>> = const { RefCell::new(None) }
    }

    #[test]
    fn each_thread_has_its_own_values_and_drops_them() {
        // WORDS uses NUMBER while it is made.
        WORDS.with_borrow_mut(|w| w.push(1));
        NUMBER.set(8);
        assert_eq!((WORDS.take(), WORDS.take(), NUMBER.replace(9)), (vec![7, 1], vec![], 8));
        std::thread::scope(|s| {
            let threads = [0, 1, 2, 3, 4, 5, 6, 7].map(|n| {
                s.spawn(move || {
                    assert_eq!(NUMBER.get(), 7);
                    NUMBER.set(n);
                    COUNTED.set(Some(Counted(n)));
                    // Nested, and itself again.
                    COUNTED.with_borrow(|c| NUMBER.with(|m| NUMBER.with(|k| assert_eq!((c.as_ref().unwrap().0, m.get(), k.get()), (n, n, n)))));
                })
            });
            // The end of the scope alone doesn't wait for values to be dropped.
            threads.into_iter().for_each(|t| t.join().unwrap());
        });
        assert_eq!((NUMBER.get(), DROPPED.load(Ordering::Relaxed)), (9, 8));
    }
}
