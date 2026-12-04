use crate::prelude::*;

/// The wings of `Parrot.calculateFlapping`: `flapSpeed` rises in the air and
/// falls on the ground or a shoulder, `flapping` restarts at 1 in the air and
/// decays, and `flap` turns by it. A client runs it for the parrots it only
/// displays.
pub fn flap(m: &mut Mob) {
    let grounded = m.on_ground || m.extra.mount.is_some();
    let a = &mut m.anim;
    a.flap_o = a.flap;
    a.flap_speed_o = a.flap_speed;
    a.flap_speed = (a.flap_speed + if grounded { -1.0 } else { 4.0 } * 0.3).clamp(0.0, 1.0);
    if !m.on_ground && a.flapping < 1.0 {
        a.flapping = 1.0;
    }
    a.flapping *= 0.9;
    a.flap += a.flapping * 2.0;
}

