use crate::prelude::*;
use crate::sync;

const JUMP: usize = 0;
const CROAK: usize = 1;
const TONGUE: usize = 2;
const SWIM_IDLE: usize = 3;
/// The animation states of the pose the frog has taken.
pub fn pose_changed(m: &mut Mob) {
    let age = m.age as f32;
    let pose = m.extra.pose;
    let states = &mut m.anim.states;
    for (state, on) in [
        (JUMP, pose == sync::LONG_JUMPING),
        (CROAK, pose == sync::CROAKING),
        (TONGUE, pose == sync::USING_TONGUE),
    ] {
        if on {
            states[state].start(age);
        } else {
            states[state].stop();
        }
    }
}

/// `Frog.tick` on a client: the idle swim while it floats still. The server
/// runs it too, for a window that shows its own mobs.
pub fn tick(m: &mut Mob) {
    let age = m.age as f32;
    let still = m.in_water && m.limb_speed <= 1.0e-5;
    m.anim.states[SWIM_IDLE].animate_when(still, age);
}

