use crate::prelude::*;

/// `NautilusModel.setupAnim` (and `ZombieNautilusCoralModel`'s corals,
/// hidden under armour).
pub fn anim(m: &Mob, s: &State, p: &mut Poses, animations: &Animations) {
    let deg = (std::f64::consts::PI / 180.0) as f32;
    let y = s.y_rot.clamp(-10.0, 10.0);
    let x = s.x_rot.clamp(-10.0, 10.0);
    p.yrot("body", y * deg);
    p.xrot("body", x * deg);
    if let Some(a) = animations.get("NautilusAnimation.SWIMMING") {
        a.apply_walk(s.pos + s.age / 5.0, s.speed + 0.2, 2.0, 3.0, p);
    }
    if m.extra.body_id().is_some() {
        p.visible("corals", false);
    }
}

