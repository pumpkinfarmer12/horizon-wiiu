use crate::prelude::*;

/// `Goat.handleEntityEvent`: 58 lowers the head, 59 raises it.
pub fn entity_event(m: &mut Mob, event: u8) {
    match event {
        58 => m.extra.goat.lowering_head = true,
        59 => m.extra.goat.lowering_head = false,
        _ => {}
    }
}

/// `Goat.aiStep`'s `lowerHeadTick`; a client runs it too.
pub fn tick(m: &mut Mob) {
    let g = &mut m.extra.goat;
    g.lower_head_tick += if g.lowering_head { 1 } else { -2 };
    g.lower_head_tick = g.lower_head_tick.clamp(0, 20);
}

/// `Goat.getRammingXHeadRot`.
pub fn ramming_x_head_rot(m: &Mob) -> f32 {
    let max = if m.is_baby() { 52.5_f32 } else { 30.0 };
    m.extra.goat.lower_head_tick as f32 / 20.0 * max * (std::f32::consts::PI / 180.0)
}

