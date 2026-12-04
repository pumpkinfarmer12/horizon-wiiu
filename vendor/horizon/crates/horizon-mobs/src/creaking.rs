use crate::prelude::*;

/// `Extra.ints` slots.
const INVULNERABLE: usize = 0;
const ATTACKING: usize = 1;
const TEARING_DOWN: usize = 3;
const EYES: usize = 4;
const NEXT_FLICKER: usize = 5;
/// `Creaking.INVULNERABILITY_ANIMATION_DURATION` and the attack animation.
const INVULNERABILITY_TICKS: i32 = 8;
const ATTACK_TICKS: i32 = 15;
pub fn tearing_down(m: &Mob) -> bool {
    m.extra.ints[TEARING_DOWN] != 0
}
fn is_active(m: &Mob) -> bool {
    m.extra.flag
}
fn can_move(m: &Mob) -> bool {
    !m.extra.flag2
}
/// `Creaking.handleEntityEvent` on a client: 66 the invulnerability flash,
/// 4 the attack swing (the sounds are the server's).
pub fn entity_event(m: &mut Mob, event: u8) {
    match event {
        66 => m.extra.ints[INVULNERABLE] = INVULNERABILITY_TICKS,
        4 => m.extra.ints[ATTACKING] = ATTACK_TICKS,
        _ => {}
    }
}

/// The clocks and keyframe states `Creaking.aiStep`, `setupAnimationStates`
/// and `checkEyeBlink` run (the server's and a client's).
pub fn animate(m: &mut Mob) {
    for slot in [INVULNERABLE, ATTACKING] {
        if m.extra.ints[slot] > 0 {
            m.extra.ints[slot] -= 1;
        }
    }
    let age = m.age as f32;
    m.anim.states[0].animate_when(m.extra.ints[ATTACKING] > 0, age);
    m.anim.states[1].animate_when(m.extra.ints[INVULNERABLE] > 0, age);
    m.anim.states[2].animate_when(tearing_down(m), age);
    // checkEyeBlink: the eyes of a creaking falling apart flicker.
    if m.death_time > m.extra.ints[NEXT_FLICKER] {
        let glowing = m.extra.ints[EYES] != 0;
        let (lo, hi) = if glowing {
            (2, 8)
        } else {
            (m.death_time / 4, m.death_time / 2)
        };
        let span = (hi - lo + 1).max(1);
        m.extra.ints[NEXT_FLICKER] = m.death_time + lo + m.random.below(span);
        m.extra.ints[EYES] = i32::from(!glowing);
    }
}

/// `CreakingModel.setupAnim`.
pub fn anim(m: &Mob, s: &State, p: &mut Poses, animations: &Animations) {
    p.xrot("head", s.x_rot.to_radians());
    p.yrot("head", s.y_rot.to_radians());
    let get = |n: &str| animations.get(Key::from("CreakingAnimation.CREAKING_").then(n));
    if can_move(m)
        && let Some(walk) = get("WALK")
    {
        walk.apply_walk(s.pos, s.speed, 1.0, 1.0, p);
    }
    for (state, name) in [
        (&m.anim.states[0], "ATTACK"),
        (&m.anim.states[1], "INVULNERABLE"),
        (&m.anim.states[2], "DEATH"),
    ] {
        if let (Some(ms), Some(a)) = (state.millis(s.age), get(name)) {
            a.apply(ms, 1.0, p);
        }
    }
}

/// `Creaking.hasGlowingEyes` / `isActive`: the eyes layer shows.
pub fn eyes_glowing(m: &Mob) -> bool {
    if tearing_down(m) {
        m.extra.ints[EYES] != 0
    } else {
        is_active(m)
    }
}

/// `Creaking.setTearingDown`: the heart was broken by someone.
pub fn set_tearing_down(m: &mut Mob) {
    m.extra.ints[TEARING_DOWN] = 1;
}

