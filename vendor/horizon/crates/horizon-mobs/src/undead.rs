use crate::prelude::*;

/// A drowned on a client: `LivingEntity.updateSwimAmount` follows the
/// swimming flag (`Drowned.isVisuallySwimming`).
pub fn drowned_client_tick(m: &mut Mob) {
    m.extra.swim.tick(m.extra.flag, m.in_water);
}

