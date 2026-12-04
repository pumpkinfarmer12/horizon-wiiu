use crate::prelude::*;

pub const FEELING_HAPPY: u8 = 1;
pub const SCENTING: u8 = 2;
pub const SNIFFING: u8 = 3;
pub const SEARCHING: u8 = 4;
pub const DIGGING: u8 = 5;
pub const RISING: u8 = 6;
fn state(m: &Mob) -> u8 {
    m.extra.variant
}
/// `Sniffer.onSyncedDataUpdated(DATA_STATE)`: the animation states of the
/// state it changed to (on a client, each tick for the state it has).
pub fn animate(m: &mut Mob) {
    let age = m.age as f32;
    let current = state(m);
    if current != m.extra.scratch[0] as u8 {
        // resetAnimations, then the state's own.
        for s in &mut m.anim.states[..5] {
            s.stop();
        }
        match current {
            FEELING_HAPPY => m.anim.states[0].start_if_stopped(age),
            SCENTING => m.anim.states[1].start_if_stopped(age),
            SNIFFING => m.anim.states[2].start_if_stopped(age),
            DIGGING => m.anim.states[3].start_if_stopped(age),
            RISING => m.anim.states[4].start_if_stopped(age),
            _ => {}
        }
        m.extra.scratch[0] = i32::from(current);
    }
}

/// `SnifferModel.setupAnim` (and `SniffletModel`'s baby transform).
pub fn anim(m: &Mob, s: &State, p: &mut Poses, animations: &Animations) {
    let get = |n: &str| animations.get(Key::from("SnifferAnimation.").then(n));
    p.xrot("head", s.x_rot.to_radians());
    p.yrot("head", s.y_rot.to_radians());
    let walk = if state(m) == SEARCHING {
        "SNIFFER_SNIFF_SEARCH"
    } else {
        "SNIFFER_WALK"
    };
    if let Some(a) = get(walk) {
        a.apply_walk(s.pos, s.speed, 9.0, 100.0, p);
    }
    let age = s.age;
    for (st, name) in [
        (&m.anim.states[3], "SNIFFER_DIG"),
        (&m.anim.states[2], "SNIFFER_LONGSNIFF"),
        (&m.anim.states[4], "SNIFFER_STAND_UP"),
        (&m.anim.states[0], "SNIFFER_HAPPY"),
        (&m.anim.states[1], "SNIFFER_SNIFFSNIFF"),
    ] {
        if let (Some(ms), Some(a)) = (st.millis(age), get(name)) {
            a.apply(ms, 1.0, p);
        }
    }
    // The baby layer is SniffletModel geometry, but SnifferRenderer wraps it
    // in a plain SnifferModel, so SnifferAnimation.BABY_TRANSFORM never runs.
}

/// `Sniffer.setState`.
pub fn set_state(m: &mut Mob, s: u8) {
    m.extra.variant = s;
}

