//! The player's own hand: how it swings, sways with the view, dips when the item changes and bobs
//! with the walk (ItemInHandRenderer, ClientAvatarState and GameRenderer, through Horizon's ports).

use crate::math::Place;

/// How an item in use is held.
#[derive(Clone, Copy, PartialEq)]
pub enum Using {
    No,
    /// Eaten or drunk: ticks left and how long it takes.
    Eat(f32, f32),
    /// A bow: ticks drawn.
    Bow(f32),
    /// A trident, a crossbow: ticks drawn.
    Spear(f32),
    Crossbow(f32),
    /// Held up some other way.
    Other,
}

#[derive(Default)]
pub struct Hand {
    height: [f32; 2],
    /// The item shown: it changes while the hand is down.
    pub shown: Option<i32>,
    /// Ticks into a swing.
    swing: Option<i32>,
    along: [f32; 2],
    /// Ticks since the last blow.
    rest: f32,
    held: Option<i32>,
    /// The other hand's item, and how far up it is.
    pub shown_off: Option<i32>,
    height_off: [f32; 2],
    /// How far walked, and how much the walk shows.
    walked: [f32; 2],
    bob: [f32; 2],
    /// The view the hand lags behind: pitch and yaw in degrees.
    lag: [[f32; 2]; 2],
    /// Ticks since being hurt, and from where.
    hurt: f32,
    hurt_from: f32,
}

fn between(a: [f32; 2], t: f32) -> f32 {
    a[0] + (a[1] - a[0]) * t
}

/// How long a swing takes, in ticks.
const SWING: i32 = 6;

/// renderPlayerArm. `f`: 1 on the right, -1 on the left.
fn arm(low: f32, a: f32, f: f32) -> Place {
    let (root, pi) = (a.sqrt(), core::f32::consts::PI);
    Place::all(&[
        Place::moved(f * (-0.3 * (root * pi).sin() + 0.64), 0.4 * (root * pi * 2.0).sin() - 0.6 - low * 0.6, -0.4 * (a * pi).sin() - 0.72),
        Place::turned(1, f * 45.0),
        Place::turned(1, f * (root * pi).sin() * 70.0),
        Place::turned(2, f * (a * a * pi).sin() * -20.0),
        Place::moved(-f, 3.6, 3.5),
        Place::turned(2, f * 120.0),
        Place::turned(0, 200.0),
        Place::turned(1, f * -135.0),
        Place::moved(f * 5.6, 0.0, 0.0),
    ])
}

impl Hand {
    pub fn swing(&mut self) {
        // A new swing cuts in halfway through the last.
        if self.swing.is_none_or(|t| t >= SWING / 2 || t < 0) {
            self.swing = Some(-1);
        }
    }

    /// Whether a swing has just begun.
    pub fn struck_now(&self) -> bool {
        self.swing == Some(-1)
    }

    /// A blow: the next is weaker until the hand has rested.
    pub fn struck(&mut self) {
        self.rest = 0.0;
    }

    /// The item was used up or placed: the hand dips.
    pub fn used(&mut self) {
        self.height[1] = 0.0;
    }

    pub fn hurt(&mut self, from: f32) {
        (self.hurt, self.hurt_from) = (10.0, from);
    }

    /// Player.getAttackStrengthScale.
    pub fn ready(&self, speed: f32, t: f32) -> f32 {
        ((self.rest + t) * speed / 20.0).clamp(0.0, 1.0)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn tick(&mut self, held: Option<i32>, off: Option<i32>, speed: f32, velocity: [f64; 3], moved: f64, on_ground: bool, view: [f32; 2]) {
        self.rest += 1.0;
        if held != self.held {
            self.held = held;
            self.rest = 0.0;
        }
        self.along[0] = self.along[1];
        self.swing = self.swing.map(|t| t + 1).filter(|t| *t < SWING);
        self.along[1] = self.swing.map_or(0.0, |t| t as f32 / SWING as f32);
        // Up to where the blow's strength says, down while the item changes.
        self.height[0] = self.height[1];
        let strength = self.ready(speed, 1.0);
        let goal = if self.shown == held { strength * strength * strength } else { 0.0 };
        self.height[1] += (goal - self.height[1]).clamp(-0.4, 0.4);
        if self.height[1] < 0.1 {
            self.shown = held;
        }
        self.height_off[0] = self.height_off[1];
        let goal = if self.shown_off == off { 1.0 } else { 0.0 };
        self.height_off[1] += f32::clamp(goal - self.height_off[1], -0.4, 0.4);
        if self.height_off[1] < 0.1 {
            self.shown_off = off;
        }
        self.walked = [self.walked[1], self.walked[1] + moved as f32 * 0.6];
        let pace = if on_ground { ((velocity[0] * velocity[0] + velocity[2] * velocity[2]).sqrt() as f32).min(0.1) } else { 0.0 };
        self.bob = [self.bob[1], self.bob[1] + (pace - self.bob[1]) * 0.4];
        self.lag[0] = self.lag[1];
        for i in 0..2 {
            let off = (view[i] - self.lag[1][i] + 180.0).rem_euclid(360.0) - 180.0;
            self.lag[1][i] += off * 0.5;
        }
        self.hurt = (self.hurt - 1.0).max(0.0);
    }

    /// How the view shakes: hurt, and walking (GameRenderer.bobHurt and bobView).
    /// `tilt`: how much of a blow's shaking is wanted.
    pub fn shake(&self, t: f32, bobbing: bool, tilt: f32) -> Place {
        let mut m = Place::HERE;
        if self.hurt > 0.0 {
            let h = ((self.hurt - t) / 10.0).max(0.0);
            let h = (h * h * h * h * core::f32::consts::PI).sin();
            m = Place::all(&[Place::turned(1, -self.hurt_from), Place::turned(2, -h * 14.0 * tilt), Place::turned(1, self.hurt_from)]);
        }
        if bobbing {
            let walk = -(self.walked[1] + (self.walked[1] - self.walked[0]) * t) * core::f32::consts::PI;
            let bob = between(self.bob, t);
            m = Place::all(&[
                m,
                Place::moved(walk.sin() * bob * 0.5, -(walk.cos() * bob).abs(), 0.0),
                Place::turned(2, walk.sin() * bob * 3.0),
                Place::turned(0, ((walk - 0.2).cos() * bob).abs() * 5.0),
            ]);
        }
        m
    }

    /// The hand's own space: shaken with the view, and a little behind it.
    pub fn space(&self, t: f32, view: [f32; 2], bobbing: bool, tilt: f32) -> Place {
        let behind = |i: usize| (view[i] - between([self.lag[0][i], self.lag[1][i]], t) + 180.0).rem_euclid(360.0) - 180.0;
        Place::all(&[self.shake(t, bobbing, tilt), Place::turned(0, behind(0) * 0.1), Place::turned(1, behind(1) * 0.1)])
    }

    /// Where the empty arm is (renderPlayerArm).
    pub fn arm(&self, t: f32) -> Place {
        arm(1.0 - between(self.height, t), between(self.along, t).max(0.0), 1.0)
    }

    /// Where a map held in both hands is, and both arms, right and left (renderTwoHandedMap).
    /// `pitch`: how far down the player looks, in degrees.
    pub fn map(&self, t: f32, pitch: f32) -> (Place, [Place; 2]) {
        let (low, a) = (1.0 - between(self.height, t), between(self.along, t).max(0.0));
        let pi = core::f32::consts::PI;
        let tilt = (1.0 - pitch / 45.0 + 0.1).clamp(0.0, 1.0);
        let tilt = 0.5 - (tilt * pi).cos() * 0.5;
        let base = Place::all(&[
            Place::moved(0.0, (a * pi).sin() * 0.1, -0.4 * (a.sqrt() * pi).sin()),
            Place::moved(0.0, 0.04 - low * 1.2 - tilt * 0.5, -0.72),
            Place::turned(0, tilt * -85.0),
        ]);
        let arm = |f: f32| Place::all(&[base, Place::turned(1, 90.0), Place::turned(1, 92.0), Place::turned(0, 45.0), Place::turned(2, f * -41.0), Place::moved(f * 0.3, -1.1, 0.45)]);
        (Place::all(&[base, Place::turned(0, (a.sqrt() * pi).sin() * 20.0), Place::scaled(2.0, 2.0, 2.0)]), [arm(1.0), arm(-1.0)])
    }

    /// Where a map held in one hand is, and its arm (renderOneHandedMap).
    pub fn small_map(&self, t: f32, left: bool) -> (Place, Place) {
        let height = if left { self.height_off } else { self.height };
        let (low, a) = (1.0 - between(height, t), if left { 0.0 } else { between(self.along, t).max(0.0) });
        let (f, pi) = (if left { -1.0 } else { 1.0 }, core::f32::consts::PI);
        let (root, over) = (a.sqrt(), Place::moved(f * 0.125, -0.125, 0.0));
        let x = (root * pi).sin();
        let map = Place::all(&[
            over,
            Place::moved(f * 0.51, -0.08 - low * 1.2, -0.75),
            Place::moved(f * -0.5 * x, 0.4 * (root * pi * 2.0).sin() - 0.3 * x, -0.3 * (a * pi).sin()),
            Place::turned(0, x * -45.0),
            Place::turned(1, f * x * -30.0),
        ]);
        (map, Place::all(&[over, Place::turned(2, f * 10.0), arm(low, a, f)]))
    }

    /// Where the item in the hand is, before its own pose (submitArmWithItem).
    pub fn item(&self, t: f32, using: Using) -> Place {
        self.place(1.0 - between(self.height, t), between(self.along, t).max(0.0), t, using)
    }

    /// The same for the other hand, mirrored.
    pub fn item_off(&self, t: f32, using: Using) -> Place {
        let mirror = Place::scaled(-1.0, 1.0, 1.0);
        Place::all(&[mirror, self.place(1.0 - between(self.height_off, t), 0.0, t, using), mirror])
    }

    fn place(&self, low: f32, a: f32, t: f32, using: Using) -> Place {
        let pi = core::f32::consts::PI;
        let at = |low: f32| Place::moved(0.56, -0.52 - low * 0.6, -0.72);
        match using {
            Using::Eat(left, whole) => {
                let time = (left - t + 1.0).max(0.0);
                let part = time / whole;
                let jog = if part < 0.8 { ((time / 4.0 * pi).cos() * 0.1).abs() } else { 0.0 };
                let near = 1.0 - part.clamp(0.0, 1.0).powi(27);
                Place::all(&[Place::moved(near * 0.6, near * -0.5 + jog, 0.0), Place::turned(1, near * 90.0), Place::turned(0, near * 10.0), Place::turned(2, near * 30.0), at(0.0)])
            }
            Using::Bow(drawn) => {
                let p = drawn / 20.0;
                let power = ((p * p + p * 2.0) / 3.0).min(1.0);
                let shake = if power > 0.1 { ((drawn - 0.1) * 1.3).sin() * (power - 0.1) * 0.004 } else { 0.0 };
                Place::all(&[
                    at(0.0),
                    Place::moved(-0.278_568_2, 0.183_443_87, 0.157_315_31),
                    Place::turned(0, -13.935),
                    Place::turned(1, 35.3),
                    Place::turned(2, -9.785),
                    Place::moved(0.0, shake, power * 0.04),
                    Place::scaled(1.0, 1.0, 1.0 + power * 0.2),
                    Place::turned(1, -45.0),
                ])
            }
            Using::Spear(drawn) => {
                let p = (drawn / 10.0).min(1.0);
                let shake = if p > 0.1 { ((drawn - 0.1) * 1.3).sin() * (p - 0.1) * 0.004 } else { 0.0 };
                Place::all(&[
                    at(0.0),
                    Place::moved(-0.5, 0.7, 0.1),
                    Place::turned(0, -55.0),
                    Place::turned(1, 35.3),
                    Place::turned(2, -9.785),
                    Place::moved(0.0, shake, p * 0.2),
                    Place::scaled(1.0, 1.0, 1.0 + p * 0.2),
                    Place::turned(1, -45.0),
                ])
            }
            Using::Crossbow(drawn) => {
                let p = (drawn / 25.0).min(1.0);
                let shake = if p > 0.1 { ((drawn - 0.1) * 1.3).sin() * (p - 0.1) * 0.004 } else { 0.0 };
                Place::all(&[
                    at(0.0),
                    Place::moved(-0.478_568_2, -0.094_387, 0.057_315_31),
                    Place::turned(0, -11.935),
                    Place::turned(1, 65.3),
                    Place::turned(2, -9.785),
                    Place::moved(0.0, shake, p * 0.04),
                    Place::scaled(1.0, 1.0, 1.0 + p * 0.2),
                    Place::turned(1, -45.0),
                ])
            }
            Using::Other => at(0.0),
            Using::No => {
                let root = a.sqrt();
                Place::all(&[
                    at(low),
                    Place::moved(-0.4 * (root * pi).sin(), 0.2 * (root * pi * 2.0).sin(), -0.2 * (a * pi).sin()),
                    Place::turned(1, 45.0 - (a * a * pi).sin() * 20.0),
                    Place::turned(2, (root * pi).sin() * -20.0),
                    Place::turned(0, (root * pi).sin() * -80.0),
                    Place::turned(1, -45.0),
                ])
            }
        }
    }
}

/// Where an item that has saved its bearer is: ten blocks out, near and back, turning.
pub fn activated(age: f32, off: [f32; 2]) -> Place {
    let t = age / 40.0;
    let curve = ((((10.25 * t - 24.95) * t + 25.5) * t - 13.8) * t + 4.0) * t;
    let way = curve * core::f32::consts::PI;
    let swing = (way * 2.0).sin().abs();
    let rock = 6.0 * (t * 8.0).cos();
    Place::all(&[
        Place::moved(off[0] * 0.3 * 16.0 / 9.0 * swing, off[1] * 0.3 * swing, -10.0 + 9.0 * way.sin()),
        Place::scaled(0.8, 0.8, 0.8),
        Place::turned(1, 900.0 * way.sin().abs()),
        Place::turned(0, rock),
        Place::turned(2, rock),
    ])
}
