use crate::prelude::*;

pub const IDLE: u8 = 0;
pub const GETTING_ITEM: u8 = 1;
pub const DROPPING_NO_ITEM: u8 = 4;
/// `CopperGolem.setupAnimationStates`, for the server and a client alike;
/// returns whether the head spin sound plays now (a client's sound is the
/// server's `LocalSound`).
pub fn animate(m: &mut Mob) -> bool {
    let mut spin = false;
    let age = m.age as f32;
    let state = m.extra.variant3;
    let st = &mut m.anim.states;
    let interaction = |st: &mut [super::keyframes::AnimationState; 6], keep: usize| {
        for (i, s) in st.iter_mut().enumerate().take(5).skip(1) {
            if i != keep {
                s.stop();
            }
        }
    };
    match state {
        IDLE => {
            interaction(st, 0);
            let tick = m.age as i32;
            if m.extra.ints[0] == tick {
                st[0].start(age);
            } else if m.extra.ints[0] == 0 {
                // The client entity's own random, not the server's.
                m.extra.ints[0] = tick + 200 + m.random.below(40);
            }
            if tick == m.extra.ints[0] + 10 {
                spin = true;
                m.extra.ints[0] = 0;
            }
        }
        s @ GETTING_ITEM..=DROPPING_NO_ITEM => {
            st[0].stop();
            m.extra.ints[0] = 0;
            interaction(st, s as usize);
            st[s as usize].start_if_stopped(age);
        }
        _ => {}
    }
    spin
}

/// `CopperGolemModel.setupAnim`.
pub fn anim(m: &Mob, s: &State, p: &mut Poses, animations: &Animations) {
    p.xrot("head", s.x_rot.to_radians());
    p.yrot("head", s.y_rot.to_radians());
    let get = |n: &str| animations.get(Key::from("CopperGolemAnimation.COPPER_GOLEM_").then(n));
    let holding = m.extra.main_hand_id().is_some() || m.extra.off_hand_id().is_some();
    if holding {
        if let Some(a) = get("WALK_ITEM") {
            a.apply_walk(s.pos, s.speed, 2.0, 2.5, p);
        }
        // poseHeldItemArmsIfStill.
        let right = p.get("right_arm");
        right[3] = right[3].min(-0.872_664_6);
        right[4] = right[4].min(-0.113_446_4);
        right[5] = right[5].min(-0.064_577_185);
        let left = p.get("left_arm");
        left[3] = left[3].min(-0.872_664_6);
        left[4] = left[4].max(0.113_446_4);
        left[5] = left[5].max(0.064_577_185);
    } else if let Some(a) = get("WALK") {
        a.apply_walk(s.pos, s.speed, 2.0, 2.5, p);
    }
    for (state, name) in [
        (&m.anim.states[0], "IDLE"),
        (&m.anim.states[1], "CHEST_INTERACTION_NOITEM_GET"),
        (&m.anim.states[2], "CHEST_INTERACTION_NOITEM_NOGET"),
        (&m.anim.states[3], "CHEST_INTERACTION_ITEM_DROP"),
        (&m.anim.states[4], "CHEST_INTERACTION_ITEM_NODROP"),
    ] {
        if let (Some(ms), Some(a)) = (state.millis(s.age), get(name)) {
            a.apply(ms, 1.0, p);
        }
    }
}

