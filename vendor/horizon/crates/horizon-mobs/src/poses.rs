//! The parts of a model while it is posed, by their names.

/// `Mth.sin` and `Mth.cos`: the game's table of 65,536 sines, which this doesn't copy. A step of the table is
/// 0.005 degrees.
pub trait Mth {
    fn msin(self) -> f32;
    fn mcos(self) -> f32;
}
impl Mth for f32 {
    fn msin(self) -> f32 {
        self.sin()
    }
    fn mcos(self) -> f32 {
        self.cos()
    }
}

/// A part's or an animation's name: its FNV-1a hash, so nothing is compared or allocated by letters.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Key(pub u32);

impl Key {
    pub const START: Key = Key(0x811C_9DC5);
    /// This name with more letters after it.
    #[inline]
    pub const fn then(self, more: &str) -> Key {
        let (mut h, b, mut i) = (self.0, more.as_bytes(), 0);
        while i < b.len() {
            h = (h ^ b[i] as u32).wrapping_mul(0x0100_0193);
            i += 1;
        }
        Key(h)
    }
    /// A name that ends with a number below 100.
    pub const fn numbered(name: &str, n: usize) -> Key {
        let mut h = Key::START.then(name).0;
        if n >= 10 {
            h = (h ^ (b'0' as u32 + (n / 10) as u32)).wrapping_mul(0x0100_0193);
        }
        Key((h ^ (b'0' as u32 + (n % 10) as u32)).wrapping_mul(0x0100_0193))
    }
}
impl From<&str> for Key {
    #[inline]
    fn from(name: &str) -> Key {
        Key::START.then(name)
    }
}

const HIDDEN: u8 = 1;
const SKIPPED: u8 = 2;

/// Part poses for one draw: x, y, z, then the turns, then the scales.
#[derive(Clone, Debug, Default)]
pub struct Poses {
    keys: Vec<Key>,
    poses: Vec<[f32; 9]>,
    flags: Vec<u8>,
    dummy: [f32; 9],
}

impl Poses {
    /// Back to a model at rest.
    pub fn reset(&mut self, parts: impl Iterator<Item = (Key, [f32; 9])>) {
        self.keys.clear();
        self.poses.clear();
        self.flags.clear();
        self.dummy = [0.0; 9];
        for (key, pose) in parts {
            self.keys.push(key);
            self.poses.push(pose);
            self.flags.push(0);
        }
    }
    /// The first part with a name keeps it, as in `ModelPart.createPartLookup`.
    pub fn find(&self, name: impl Into<Key>) -> Option<usize> {
        let key = name.into();
        self.keys.iter().position(|k| *k == key)
    }
    pub fn get(&mut self, name: impl Into<Key>) -> &mut [f32; 9] {
        match self.find(name) {
            Some(i) => &mut self.poses[i],
            None => &mut self.dummy,
        }
    }
    pub fn has(&self, name: impl Into<Key>) -> bool {
        self.find(name).is_some()
    }
    /// The pose of the model's part number `i`.
    pub fn at(&self, i: usize) -> &[f32; 9] {
        &self.poses[i]
    }
    /// `ModelPart.offsetPos` and the others.
    pub fn add(&mut self, i: usize, first: usize, v: [f32; 3]) {
        for (a, b) in self.poses[i][first..first + 3].iter_mut().zip(v) {
            *a += b;
        }
    }
    /// `ModelPart.visible` is off: neither it nor its children show.
    pub fn is_hidden(&self, i: usize) -> bool {
        self.flags[i] & HIDDEN != 0
    }
    /// `ModelPart.skipDraw`: it doesn't show, but its children do.
    pub fn is_skipped(&self, i: usize) -> bool {
        self.flags[i] & SKIPPED != 0
    }
    pub fn skip_draw(&mut self, name: impl Into<Key>) {
        if let Some(i) = self.find(name) {
            self.flags[i] |= SKIPPED;
        }
    }
    pub fn xrot(&mut self, n: impl Into<Key>, v: f32) {
        self.get(n)[3] = v;
    }
    pub fn yrot(&mut self, n: impl Into<Key>, v: f32) {
        self.get(n)[4] = v;
    }
    pub fn zrot(&mut self, n: impl Into<Key>, v: f32) {
        self.get(n)[5] = v;
    }
    /// `ModelPart.visible = v`
    pub fn visible(&mut self, n: impl Into<Key>, v: bool) {
        if let Some(i) = self.find(n) {
            self.flags[i] = self.flags[i] & !HIDDEN | if v { 0 } else { HIDDEN };
        }
    }
}
