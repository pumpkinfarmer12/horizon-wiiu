use crate::prelude::*;

/// WitchModel.setupAnim (VillagerModel base with a wobbling nose).
pub fn anim(m: &Mob, s: &State, p: &mut Poses) {
    p.yrot("head", s.y_rot.to_radians());
    p.xrot("head", s.x_rot.to_radians());
    p.xrot("right_leg", (s.pos * 0.6662).mcos() * 1.4 * s.speed * 0.5);
    p.xrot(
        "left_leg",
        (s.pos * 0.6662 + std::f32::consts::PI).mcos() * 1.4 * s.speed * 0.5,
    );
    let speed = 0.01 * (m.id % 10) as f32;
    let deg = PI / 180.0;
    p.xrot("nose", (s.age * speed).msin() * 4.5 * deg);
    p.zrot("nose", (s.age * speed).mcos() * 2.5 * deg);
    if m.extra.main_hand_id().is_some() {
        let n = p.get("nose");
        n[0] = 0.0;
        n[1] = 1.0;
        n[2] = -1.5;
        n[3] = -0.9;
    }
    let _ = Species::Witch;
}

/// `WitchRenderer.extractRenderState`'s `isHoldingPotion`: the main hand holds
/// a potion, either a drunk one (kept by the potion's name, `drink`) or a
/// plain potion item.
pub fn holds_potion(item: &str) -> bool {
    matches!(
        item,
        "minecraft:potion"
            | "minecraft:water_breathing"
            | "minecraft:fire_resistance"
            | "minecraft:healing"
            | "minecraft:swiftness"
    )
}

