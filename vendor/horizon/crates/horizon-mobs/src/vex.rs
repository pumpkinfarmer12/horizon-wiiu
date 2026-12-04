use crate::prelude::*;

/// `VexModel.setupAnim`.
pub fn anim(m: &Mob, s: &State, p: &mut Poses) {
    p.yrot("head", s.y_rot.to_radians());
    p.xrot("head", s.x_rot.to_radians());
    let bob = (s.age * 5.5 * (PI / 180.0)).mcos() * 0.1;
    p.zrot("right_arm", PI / 5.0 + bob);
    p.zrot("left_arm", -(PI / 5.0 + bob));
    if m.extra.flag {
        p.xrot("body", 0.0);
        // setArmsCharging
        let (right, left) = (
            m.extra.main_hand_id().is_some(),
            m.extra.off_hand_id().is_some(),
        );
        if !right && !left {
            p.xrot("right_arm", -1.221_730_5);
            p.yrot("right_arm", PI / 12.0);
            p.zrot("right_arm", -0.471_238_88 - bob);
            p.xrot("left_arm", -1.221_730_5);
            p.yrot("left_arm", -PI / 12.0);
            p.zrot("left_arm", 0.471_238_88 + bob);
        } else {
            let sword = (std::f64::consts::PI * 7.0 / 6.0) as f32;
            if right {
                p.xrot("right_arm", sword);
                p.yrot("right_arm", PI / 12.0);
                p.zrot("right_arm", -0.471_238_88 - bob);
            }
            if left {
                p.xrot("left_arm", sword);
                p.yrot("left_arm", -PI / 12.0);
                p.zrot("left_arm", 0.471_238_88 + bob);
            }
        }
    } else {
        p.xrot("body", PI / 20.0);
    }
    let deg = PI / 180.0;
    let wing = 1.099_557_4 + (s.age * 45.836_624 * deg).mcos() * deg * 16.2;
    p.yrot("left_wing", wing);
    p.yrot("right_wing", -wing);
    p.xrot("left_wing", 0.471_238_88);
    p.zrot("left_wing", -0.471_238_88);
    p.xrot("right_wing", 0.471_238_88);
    p.zrot("right_wing", 0.471_238_88);
}

