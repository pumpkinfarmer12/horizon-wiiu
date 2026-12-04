use crate::prelude::*;

/// `SulfurCube.hasBody`: it has swallowed a block.
pub fn has_body(m: &Mob) -> bool {
    m.extra.body.is_some()
}
fn fuse(m: &Mob) -> i32 {
    m.extra.counter2 - 1
}
fn primed(m: &Mob) -> bool {
    fuse(m) >= 0
}
/// Client copy of `tickFuse`: count the fuse down for the renderer. The
/// server alone explodes (`tick_fuse`); a guest never fires `Explode` here.
pub fn client_tick(m: &mut Mob) {
    if m.extra.counter2 > 1 {
        m.extra.counter2 -= 1;
    }
}

/// `SulfurCubeRenderer.scale` (after the cube's size and squish, flat when
/// holding a block): the fuse swell, half size for an adult and the lift.
pub fn scale(m: &Mob, alpha: f32) -> glam::Mat4 {
    let size = m.extra.size.max(1) as f32;
    let squish = if has_body(m) {
        0.0
    } else {
        m.anim.lerp(0, alpha) / (size * 0.5 + 1.0)
    };
    let w = 1.0 / (squish + 1.0);
    let mut t = glam::Mat4::from_scale(glam::Vec3::splat(0.999))
        * glam::Mat4::from_translation(glam::Vec3::new(0.0, 0.001, 0.0))
        * glam::Mat4::from_scale(glam::Vec3::new(w * size, 1.0 / w * size, w * size));
    let fuse = if primed(m) {
        fuse(m) as f32 - alpha + 1.0
    } else {
        0.0
    };
    if fuse < 10.0 && fuse > 0.0 {
        let g = (1.0f32 - fuse / 10.0).clamp(0.0, 1.0);
        let s = 1.0 + g * g * g * g * 0.3;
        t *= glam::Mat4::from_scale(glam::Vec3::splat(s));
    }
    let baby = m.is_baby();
    let (offset, down) = if baby { (1.24, 1.0) } else { (0.98, 0.5) };
    t * glam::Mat4::from_scale(glam::Vec3::splat(down))
        * glam::Mat4::from_translation(glam::Vec3::new(0.0, offset - 1.0 / 16.0, 0.0))
}

