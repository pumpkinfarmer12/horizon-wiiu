use crate::prelude::*;

const JUMP_TICKS: usize = 0;
const JUMP_DURATION: usize = 1;
const IDLE_TIMEOUT: usize = 3;
const CLIENT_JUMP_TICKS: usize = 4;
const CLIENT_JUMP_DURATION: usize = 5;
/// Rabbit.baseTick: the idle timeout branch precedes the hop clock branch.
pub fn base_tick(m: &mut Mob) {
    let age = m.age as f32;
    let leashed = m.extra.leashed;
    if m.extra.ints[IDLE_TIMEOUT] <= 0 && !leashed && !m.no_ai {
        m.extra.ints[IDLE_TIMEOUT] = m.random.below(40) + 180;
        m.anim.states[1].start(age);
    } else if m.extra.ints[CLIENT_JUMP_TICKS] > 0 {
        m.anim.states[0].start_if_stopped(age);
        m.anim.states[1].stop();
    } else {
        m.extra.ints[IDLE_TIMEOUT] -= 1;
        m.anim.states[0].stop();
    }
    if leashed {
        m.anim.states[1].stop();
    }
}

/// Rabbit.aiStep runs after the living physics; the fifteenth tick still renders the hop.
pub fn post_tick(m: &mut Mob) {
    for (ticks, duration) in [
        (JUMP_TICKS, JUMP_DURATION),
        (CLIENT_JUMP_TICKS, CLIENT_JUMP_DURATION),
    ] {
        if m.extra.ints[ticks] != m.extra.ints[duration] {
            m.extra.ints[ticks] += 1;
        } else if m.extra.ints[duration] != 0 {
            m.extra.ints[ticks] = 0;
            m.extra.ints[duration] = 0;
            if ticks == JUMP_TICKS {
                m.jumping = false;
            }
        }
    }
}

/// Rabbit.handleEntityEvent(1): reset the counter without starting the clock early.
pub fn hop_event(m: &mut Mob) {
    m.extra.ints[CLIENT_JUMP_DURATION] = 15;
    m.extra.ints[CLIENT_JUMP_TICKS] = 0;
}

