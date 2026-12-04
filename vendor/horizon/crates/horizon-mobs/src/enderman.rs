use crate::prelude::*;

/// EndermanModel.setupAnim: half-speed clamped limbs, held-block arms, creepy head.
/// Humanoid riding pose runs first (`isPassenger`); only xRot is halved/clamped after.
pub fn anim(m: &Mob, s: &State, p: &mut Poses) {
    super::anim::humanoid_pub(p, s, m);
    for part in ["right_arm", "left_arm", "right_leg", "left_leg"] {
        let x = p.get(part)[3] * 0.5;
        p.xrot(part, x.clamp(-0.4, 0.4));
    }
    if m.extra.carried.is_some() {
        p.xrot("right_arm", -0.5);
        p.xrot("left_arm", -0.5);
        p.zrot("right_arm", 0.05);
        p.zrot("left_arm", -0.05);
    }
    if m.extra.flag {
        p.get("head")[1] -= 5.0;
        p.get("hat")[1] += 5.0;
    }
}

