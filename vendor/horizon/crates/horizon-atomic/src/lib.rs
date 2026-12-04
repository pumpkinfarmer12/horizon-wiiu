//! `std::sync::atomic`, with `AtomicU64` and `AtomicI64` on every target.
//!
//! The Wii U's PowerPC 750 has only 32-bit atomic instructions (`lwarx`/`stwcx.`), so std has no
//! 64-bit atomics there. On such targets the two types are a `u64`/`i64` behind a `std::sync::Mutex`,
//! with std's atomic API. A mutex rather than a spin lock: on Cafe OS a contended std mutex sleeps on an
//! OS event, where `portable-atomic`'s spin lock (tried first) was seen stuck "locked" with no holder,
//! spinning in `OSYieldThread` forever, both in Cemu and in the protocol test run. An uncontended access
//! is one compare-and-swap and one store either way. Everywhere else this is exactly
//! `std::sync::atomic`, so desktop builds are unchanged.
//!
//! Use it as a drop-in path: `use horizon_atomic::{AtomicU64, Ordering};`.

pub use std::sync::atomic::*;

mod local;
pub use local::LocalKey;

#[cfg(target_os = "cafe")]
pub use table_thread_local as thread_local;
#[cfg(not(target_os = "cafe"))]
pub use std::thread_local;

#[cfg(not(target_has_atomic = "64"))]
mod wide {
    use std::sync::atomic::Ordering;
    use std::sync::{Mutex, MutexGuard};

    macro_rules! wide_atomic {
        ($name:ident, $int:ty) => {
            #[doc = concat!("`std::sync::atomic::", stringify!($name), "` for targets without 64-bit atomics.")]
            #[derive(Default)]
            pub struct $name(Mutex<$int>);

            impl $name {
                pub const fn new(value: $int) -> Self {
                    Self(Mutex::new(value))
                }

                /// The value, whatever a panic elsewhere did: a plain integer is never left half-written.
                fn lock(&self) -> MutexGuard<'_, $int> {
                    self.0.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
                }

                /// Runs `f` on the value under the lock; returns the old value.
                fn modify(&self, f: impl FnOnce($int) -> $int) -> $int {
                    let mut v = self.lock();
                    let old = *v;
                    *v = f(old);
                    old
                }

                pub fn into_inner(self) -> $int {
                    self.0.into_inner().unwrap_or_else(|poisoned| poisoned.into_inner())
                }

                pub fn get_mut(&mut self) -> &mut $int {
                    self.0.get_mut().unwrap_or_else(|poisoned| poisoned.into_inner())
                }

                pub fn load(&self, _: Ordering) -> $int {
                    *self.lock()
                }

                pub fn store(&self, value: $int, _: Ordering) {
                    *self.lock() = value;
                }

                pub fn swap(&self, value: $int, _: Ordering) -> $int {
                    self.modify(|_| value)
                }

                pub fn compare_exchange(
                    &self,
                    current: $int,
                    new: $int,
                    _: Ordering,
                    _: Ordering,
                ) -> Result<$int, $int> {
                    let mut v = self.lock();
                    if *v == current {
                        *v = new;
                        Ok(current)
                    } else {
                        Err(*v)
                    }
                }

                /// Never fails spuriously: the lock makes the exchange exact.
                pub fn compare_exchange_weak(
                    &self,
                    current: $int,
                    new: $int,
                    success: Ordering,
                    failure: Ordering,
                ) -> Result<$int, $int> {
                    self.compare_exchange(current, new, success, failure)
                }

                pub fn fetch_add(&self, value: $int, _: Ordering) -> $int {
                    self.modify(|v| v.wrapping_add(value))
                }

                pub fn fetch_sub(&self, value: $int, _: Ordering) -> $int {
                    self.modify(|v| v.wrapping_sub(value))
                }

                pub fn fetch_and(&self, value: $int, _: Ordering) -> $int {
                    self.modify(|v| v & value)
                }

                pub fn fetch_nand(&self, value: $int, _: Ordering) -> $int {
                    self.modify(|v| !(v & value))
                }

                pub fn fetch_or(&self, value: $int, _: Ordering) -> $int {
                    self.modify(|v| v | value)
                }

                pub fn fetch_xor(&self, value: $int, _: Ordering) -> $int {
                    self.modify(|v| v ^ value)
                }

                pub fn fetch_max(&self, value: $int, _: Ordering) -> $int {
                    self.modify(|v| v.max(value))
                }

                pub fn fetch_min(&self, value: $int, _: Ordering) -> $int {
                    self.modify(|v| v.min(value))
                }

                /// std's `fetch_update`; `f` runs under the lock, once.
                pub fn fetch_update(
                    &self,
                    _: Ordering,
                    _: Ordering,
                    f: impl FnOnce($int) -> Option<$int>,
                ) -> Result<$int, $int> {
                    let mut v = self.lock();
                    let old = *v;
                    match f(old) {
                        Some(new) => {
                            *v = new;
                            Ok(old)
                        }
                        None => Err(old),
                    }
                }

                /// std's `try_update`: `f` returning `None` leaves the value and returns `Err`.
                pub fn try_update(
                    &self,
                    set_order: Ordering,
                    fetch_order: Ordering,
                    f: impl FnOnce($int) -> Option<$int>,
                ) -> Result<$int, $int> {
                    self.fetch_update(set_order, fetch_order, f)
                }

                /// std's `update`: applies `f`; returns the previous value.
                pub fn update(&self, _: Ordering, _: Ordering, f: impl FnOnce($int) -> $int) -> $int {
                    self.modify(f)
                }
            }

            impl From<$int> for $name {
                fn from(value: $int) -> Self {
                    Self::new(value)
                }
            }

            impl std::fmt::Debug for $name {
                fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                    std::fmt::Debug::fmt(&*self.lock(), f)
                }
            }
        };
    }

    wide_atomic!(AtomicU64, u64);
    wide_atomic!(AtomicI64, i64);
}

#[cfg(not(target_has_atomic = "64"))]
pub use wide::{AtomicI64, AtomicU64};
