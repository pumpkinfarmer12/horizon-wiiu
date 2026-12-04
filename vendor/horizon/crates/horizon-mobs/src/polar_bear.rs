use crate::prelude::*;

/// `anim.v` slot of `clientSideStandAnimation`.
pub const STAND: usize = 0;
/// `STAND_ANIMATION_TICKS`.
const STAND_TICKS: f32 = 6.0;
/// `PolarBear.tick`'s client half: `clientSideStandAnimation` follows the
/// synched standing flag by one tick a tick. A client of a server runs it
/// too.
pub fn client_tick(m: &mut Mob) {
    let v = m.anim.v[STAND];
    m.anim.vo[STAND] = v;
    let step = if m.extra.flag { 1.0 } else { -1.0 };
    m.anim.v[STAND] = (v + step).clamp(0.0, STAND_TICKS);
}

/// `PolarBear.getStandingAnimationScale`.
pub fn standing_scale(m: &Mob, partial: f32) -> f32 {
    m.anim.lerp(STAND, partial) / STAND_TICKS
}

