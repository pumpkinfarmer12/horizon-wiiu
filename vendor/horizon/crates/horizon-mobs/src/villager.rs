use crate::prelude::*;

pub fn sleeping(m: &Mob) -> bool {
    m.extra.pose == crate::sync::SLEEPING
}
/// How it lies in its bed: the turn, and which way the pillow is.
pub fn sleep_pose(m: &Mob) -> Option<(f32, [f32; 2])> {
    if !sleeping(m) {
        return None;
    }
    match m.extra.bed {
        1 => Some((270.0, [0.0, -1.0])),
        2 => Some((90.0, [0.0, 1.0])),
        3 => Some((0.0, [-1.0, 0.0])),
        4 => Some((180.0, [1.0, 0.0])),
        _ => None,
    }
}

/// `VillagerModel.setupAnim`.
pub fn anim(m: &Mob, s: &State, p: &mut Poses) {
    let awake = !sleeping(m);
    p.yrot("head", if awake { s.y_rot.to_radians() } else { 0.0 });
    p.xrot("head", if awake { s.x_rot.to_radians() } else { 0.0 });
    if m.extra.ints[0] > 0 {
        p.zrot("head", 0.3 * (0.45 * s.age).msin());
        p.xrot("head", 0.4);
    } else {
        p.zrot("head", 0.0);
    }
    let leg = (s.pos * 0.6662).mcos() * 1.4 * s.speed * 0.5;
    p.xrot("right_leg", leg);
    p.xrot(
        "left_leg",
        (s.pos * 0.6662 + PI).mcos() * 1.4 * s.speed * 0.5,
    );
    p.yrot("right_leg", 0.0);
    p.yrot("left_leg", 0.0);
}

