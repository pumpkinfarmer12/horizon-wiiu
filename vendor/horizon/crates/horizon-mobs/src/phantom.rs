use crate::prelude::*;

/// `PhantomModel.setupAnim` (flap time offset by the id).
pub fn anim(m: &Mob, s: &State, p: &mut Poses) {
    let flap = (m.id as f32 * 3.0 + s.age) * 7.448_451_f32.to_radians();
    let wing = flap.mcos() * 16.0f32.to_radians();
    p.zrot("left_wing_base", wing);
    p.zrot("left_wing_tip", wing);
    p.zrot("right_wing_base", -wing);
    p.zrot("right_wing_tip", -wing);
    let tail = -(5.0 + (flap * 2.0).mcos() * 5.0f32).to_radians();
    p.xrot("tail_base", tail);
    p.xrot("tail_tip", tail);
}

