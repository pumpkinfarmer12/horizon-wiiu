use crate::prelude::*;

pub fn resting(m: &Mob) -> bool {
    m.extra.flag
}
/// `Bat.setupAnimationStates`: client visuals, without changing server motion.
pub fn setup_animation_states(m: &mut Mob) {
    let age = m.age as f32;
    if resting(m) {
        m.anim.states[0].stop();
        m.anim.states[1].start_if_stopped(age);
    } else {
        m.anim.states[1].stop();
        m.anim.states[0].start_if_stopped(age);
    }
}

/// `Bat.setResting`.
pub fn set_resting(m: &mut Mob, value: bool) {
    m.extra.flag = value;
}

