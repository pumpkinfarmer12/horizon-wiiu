use crate::prelude::*;

pub const STANDING: u8 = 0;
pub const SHOOTING: u8 = 1;
pub const INHALING: u8 = 2;
pub const LONG_JUMPING: u8 = 3;
pub const SLIDING: u8 = 4;
fn pose(m: &Mob) -> u8 {
    m.extra.variant3
}
/// The client's pose-driven animation states (`onSyncedDataUpdated` and
/// `Breeze.tick`).
pub fn ai_step(m: &mut Mob) {
    let age = m.age as f32;
    let current = pose(m);
    if current != m.extra.variant {
        // resetAnimations, then the pose's own animation.
        let st = &mut m.anim.states;
        st[1].stop();
        st[0].stop();
        st[4].stop();
        st[5].stop();
        match current {
            SHOOTING => st[1].start_if_stopped(age),
            INHALING => st[4].start_if_stopped(age),
            SLIDING => st[2].start_if_stopped(age),
            _ => {}
        }
        m.extra.variant = current;
    }
    if current == LONG_JUMPING {
        m.anim.states[5].start_if_stopped(age);
    }
    m.anim.states[0].start_if_stopped(age);
    if current != SLIDING && m.anim.states[2].started.is_some() {
        m.anim.states[3].start(age);
        m.anim.states[2].stop();
    }
}

/// `BreezeModel.setupAnim`: the six keyframe animations.
pub fn anim(m: &Mob, s: &State, p: &mut Poses, animations: &Animations) {
    let age = s.age;
    for (state, name) in [
        (&m.anim.states[0], "IDLE"),
        (&m.anim.states[1], "SHOOT"),
        (&m.anim.states[2], "SLIDE"),
        (&m.anim.states[3], "SLIDE_BACK"),
        (&m.anim.states[4], "INHALE"),
        (&m.anim.states[5], "JUMP"),
    ] {
        if let (Some(ms), Some(a)) = (
            state.millis(age),
            animations.get(Key::from("BreezeAnimation.").then(name)),
        ) {
            a.apply(ms, 1.0, p);
        }
    }
}

pub fn set_pose_id(m: &mut Mob, id: u8) {
    set_pose(
        m,
        match id {
            16 => SHOOTING,
            17 => INHALING,
            6 => LONG_JUMPING,
            15 => SLIDING,
            _ => STANDING,
        },
    );
}

pub fn set_pose(m: &mut Mob, pose: u8) {
    m.extra.variant3 = pose;
}

