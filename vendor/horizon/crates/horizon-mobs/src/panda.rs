use crate::body_anim::Panda as Pose;
use crate::prelude::*;

/// `DATA_ID_FLAGS`.
pub const FLAG_SNEEZE: u8 = 2;
pub const FLAG_ROLL: u8 = 4;
pub const FLAG_SIT: u8 = 8;
pub const FLAG_ON_BACK: u8 = 16;
/// `Panda.Gene.WORRIED`
const WORRIED: u8 = 2;

fn st(m: &mut Mob) -> &mut State {
    &mut m.extra.panda
}
fn get(m: &Mob) -> Option<&State> {
    Some(&m.extra.panda)
}
fn lerp(t: f32, a: f32, b: f32) -> f32 {
    a + t * (b - a)
}
pub fn is_rolling(m: &Mob) -> bool {
    m.extra.panda.flags & FLAG_ROLL != 0
}
pub fn is_sitting(m: &Mob) -> bool {
    m.extra.panda.flags & FLAG_SIT != 0
}
pub fn is_on_back(m: &Mob) -> bool {
    m.extra.panda.flags & FLAG_ON_BACK != 0
}

#[derive(Clone, Debug, Default)]
pub struct State {
    /// `DATA_ID_FLAGS` (sneezing, rolling, sitting, on its back).
    pub flags: u8,
    /// `UNHAPPY_COUNTER`, `SNEEZE_COUNTER` and `EAT_COUNTER`.
    pub unhappy: i32,
    pub sneeze: i32,
    pub eat: i32,
    /// `rollCounter`, which a client counts for itself.
    pub roll_counter: i32,
    /// `sitAmount`, `onBackAmount` and `rollAmount` with the tick before.
    sit_amount: [f32; 2],
    on_back_amount: [f32; 2],
    roll_amount: [f32; 2],
    /// `isScared` as of the last tick (the model and the item layer read it).
    scared: bool,
}

/// `updateSitAmount`, `updateOnBackAnimation` and `updateRollAmount`.
fn step_amount(amount: &mut [f32; 2], on: bool) {
    amount[0] = amount[1];
    amount[1] = if on {
        (amount[1] + 0.15).min(1.0)
    } else {
        (amount[1] - 0.19).max(0.0)
    };
}

fn update_amounts(m: &mut Mob) {
    let (sit, back, roll) = (is_sitting(m), is_on_back(m), is_rolling(m));
    let s = st(m);
    step_amount(&mut s.sit_amount, sit);
    step_amount(&mut s.on_back_amount, back);
    step_amount(&mut s.roll_amount, roll);
}

/// `Panda.tick` for a panda a client only displays: the flags and counters
/// are the server's; the amounts and the roll count are the client's own.
pub fn client_tick(m: &mut Mob, thundering: bool) {
    if is_rolling(m) {
        // Panda.handleRoll: a client counts the roll and leaves the motion to the server.
        st(m).roll_counter += 1;
        if st(m).roll_counter > 32 {
            st(m).flags &= !FLAG_ROLL;
        }
    } else {
        st(m).roll_counter = 0;
    }
    if is_sitting(m) {
        m.head_pitch = 0.0;
    }
    st(m).scared = thundering && m.extra.variant == WORRIED;
    update_amounts(m);
}

/// What `PandaRenderState` gives `PandaModel.setupAnim`.
pub fn pose(m: &Mob, partial: f32) -> Pose {
    let Some(s) = get(m) else {
        return Pose::default();
    };
    let amount = |a: &[f32; 2]| lerp(partial, a[0], a[1]);
    Pose {
        unhappy: s.unhappy > 0,
        sneezing: s.flags & FLAG_SNEEZE != 0,
        sneeze_time: s.sneeze,
        eating: s.eat > 0,
        scared: s.scared,
        sit_amount: amount(&s.sit_amount),
        lie_on_back_amount: amount(&s.on_back_amount),
        roll_amount: if m.is_baby() {
            0.0
        } else {
            amount(&s.roll_amount)
        },
    }
}

/// `PandaRenderer.setupRotations` after the common ones: the roll over, the
/// sit up and the lie on its back, and a scared panda's shiver.
pub fn rotations(m: &Mob, partial: f32) -> glam::Mat4 {
    use glam::{Mat4, Vec3};
    let Some(s) = get(m) else {
        return Mat4::IDENTITY;
    };
    let baby = m.is_baby();
    let x_rot = m.previous_head_pitch + (m.head_pitch - m.previous_head_pitch) * partial;
    let mut t = Mat4::IDENTITY;
    let translate = |y: f32| Mat4::from_translation(Vec3::new(0.0, y, 0.0));
    let tilt = |degrees: f32| Mat4::from_rotation_x(degrees.to_radians());
    if s.roll_counter > 0 {
        let time = s.roll_counter as f32 + partial;
        let (pos, frac) = (time.floor() as i32, time.fract());
        let next = pos + 1;
        let y = if baby { 0.3 } else { 0.8 };
        // getAngle: the angle between this step and the next, except in the
        // last step of a quarter.
        let angle = |this: f32, next_angle: f32, threshold: i32| {
            if next < threshold {
                lerp(frac, this, next_angle)
            } else {
                this
            }
        };
        let quarter = pos / 8;
        if (0..4).contains(&quarter) {
            let base = 90.0 * quarter as f32;
            let step = |p: i32| base + 90.0 * (p - quarter * 8) as f32 / 7.0;
            let a = angle(step(pos), step(next), (quarter + 1) * 8);
            let lift = match quarter {
                0 => (y + 0.2) * (a / 90.0),
                1 => y + 0.2 + (y - 0.2) * (a - 90.0) / 90.0,
                2 => y + y * (270.0 - a) / 90.0,
                _ => y * ((360.0 - a) / 90.0),
            };
            t = t * translate(lift) * tilt(-a);
        }
    }
    let sit = s.sit_amount;
    let sit = lerp(partial, sit[0], sit[1]);
    if sit > 0.0 {
        t = t * translate(0.8 * sit) * tilt(lerp(sit, x_rot, x_rot + 90.0)) * translate(-sit);
        if s.scared {
            let age = m.age as f32 + partial;
            let shake = (crate::cos(f64::from(age * 1.25))
                * std::f64::consts::PI
                * f64::from(0.05_f32)) as f32;
            t *= Mat4::from_rotation_y(shake.to_radians());
            if baby {
                t *= Mat4::from_translation(Vec3::new(0.0, 0.8, 0.55));
            }
        }
    }
    let back = lerp(partial, s.on_back_amount[0], s.on_back_amount[1]);
    if back > 0.0 {
        let y = if baby { 0.5 } else { 1.3 };
        t = t * translate(y * back) * tilt(lerp(back, x_rot, x_rot + 180.0));
    }
    t
}

/// `PandaHoldsItemLayer`: where the item in its mouth sits, in the model's
/// space, while it sits and eats.
pub fn item_offset(m: &Mob, partial: f32) -> Option<glam::Mat4> {
    let s = get(m)?;
    if m.extra.main_hand_id().is_none() || s.flags & FLAG_SIT == 0 || s.scared {
        return None;
    }
    let (mut y, mut z) = (1.4_f32, -0.6_f32);
    if s.eat > 0 {
        let bite = ((m.age as f32 + partial) * 0.6).msin();
        z -= 0.2 * bite + 0.2;
        y -= 0.09 * bite;
    }
    Some(glam::Mat4::from_translation(glam::Vec3::new(0.1, y, z)))
}

/// `UNHAPPY_COUNTER` and `SNEEZE_COUNTER` from a server.
pub fn set_unhappy(m: &mut Mob, unhappy: i32) {
    st(m).unhappy = unhappy;
}

pub fn set_sneeze(m: &mut Mob, sneeze: i32) {
    st(m).sneeze = sneeze;
}

/// `EAT_COUNTER` from a server.
pub fn set_eat(m: &mut Mob, eat: i32) {
    st(m).eat = eat;
}

/// `DATA_ID_FLAGS` from a server.
pub fn set_flags(m: &mut Mob, flags: u8) {
    st(m).flags = flags;
}
