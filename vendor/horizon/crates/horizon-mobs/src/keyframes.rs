//! Vanilla's keyframe animations (`AnimationDefinition`, `AnimationChannel`, `KeyframeAnimation`), applied to a
//! pose as `KeyframeAnimation.Entry.apply` does.
use crate::poses::{Key, Poses};

/// Which of a part's nine numbers a channel changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Position = 0,
    Rotation = 3,
    Scale = 6,
}

#[derive(Clone, Copy, Debug)]
pub struct Keyframe {
    pub time: f32,
    pub pre: [f32; 3],
    pub post: [f32; 3],
    /// `CATMULLROM` rather than `LINEAR`.
    pub smooth: bool,
}

#[derive(Clone, Debug)]
pub struct Channel {
    pub bone: Key,
    pub target: Target,
    pub keyframes: Vec<Keyframe>,
}

/// `Mth.catmullrom`
fn catmullrom(t: f32, a: f32, b: f32, c: f32, d: f32) -> f32 {
    0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (3.0 * b - a - 3.0 * c + d) * t * t * t)
}

impl Channel {
    fn sample(&self, seconds: f32, scale: f32) -> [f32; 3] {
        let k = &self.keyframes;
        let Some(last) = k.len().checked_sub(1) else { return [0.0; 3] };
        let prev = k.partition_point(|k| k.time < seconds).saturating_sub(1).min(last);
        let next = (prev + 1).min(last);
        let (a, b) = (&k[prev], &k[next]);
        let t = if next != prev { ((seconds - a.time) / (b.time - a.time)).clamp(0.0, 1.0) } else { 0.0 };
        if b.smooth {
            let (before, after) = (&k[prev.saturating_sub(1)], &k[(next + 1).min(last)]);
            std::array::from_fn(|i| catmullrom(t, before.post[i], a.post[i], b.post[i], after.post[i]) * scale)
        } else {
            std::array::from_fn(|i| (a.post[i] + (b.pre[i] - a.post[i]) * t) * scale)
        }
    }
}

#[derive(Clone, Debug)]
pub struct Animation {
    pub name: Key,
    pub length: f32,
    pub looping: bool,
    pub channels: Vec<Channel>,
}

impl Animation {
    /// `KeyframeAnimation.apply(millis, scale)`: offsets added to each bone's pose.
    pub fn apply(&self, millis: i64, scale: f32, poses: &mut Poses) {
        let mut seconds = millis as f32 / 1000.0;
        if self.looping && self.length > 0.0 {
            seconds %= self.length;
        }
        for c in &self.channels {
            let Some(i) = poses.find(c.bone) else { continue };
            let v = c.sample(seconds, scale);
            poses.add(i, c.target as usize, v);
        }
    }
    /// `KeyframeAnimation.applyWalk(pos, speed, speedFactor, scaleFactor)`
    pub fn apply_walk(&self, pos: f32, speed: f32, speed_factor: f32, scale_factor: f32, poses: &mut Poses) {
        self.apply((pos * 50.0 * speed_factor) as i64, (speed * scale_factor).min(1.0), poses);
    }
}

/// All of them, by name.
#[derive(Clone, Debug, Default)]
pub struct Animations(Vec<Animation>);

impl Animations {
    pub fn new(mut list: Vec<Animation>) -> Animations {
        list.sort_by_key(|a| a.name);
        Animations(list)
    }
    pub fn get(&self, name: impl Into<Key>) -> Option<&Animation> {
        let name = name.into();
        self.0.binary_search_by_key(&name, |a| a.name).ok().map(|i| &self.0[i])
    }
    pub fn len(&self) -> usize {
        self.0.len()
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// `AnimationState`: a start time in ticks while started.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AnimationState {
    pub started: Option<f32>,
}
impl AnimationState {
    pub fn start(&mut self, age: f32) {
        self.started = Some(age);
    }
    pub fn start_if_stopped(&mut self, age: f32) {
        if self.started.is_none() {
            self.started = Some(age);
        }
    }
    pub fn stop(&mut self) {
        self.started = None;
    }
    /// `AnimationState.fastForward`: the animation is `ticks` further on.
    pub fn fast_forward(&mut self, ticks: i32) {
        if let Some(s) = &mut self.started {
            *s -= ticks as f32;
        }
    }
    pub fn animate_when(&mut self, condition: bool, age: f32) {
        if condition { self.start_if_stopped(age) } else { self.stop() }
    }
    /// Milliseconds since the start at render time `age` (ticks + partial).
    pub fn millis(&self, age: f32) -> Option<i64> {
        self.started.map(|s| ((age - s) * 50.0) as i64)
    }
}
