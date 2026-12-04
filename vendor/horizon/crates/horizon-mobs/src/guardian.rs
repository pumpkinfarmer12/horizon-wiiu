use crate::prelude::*;

pub const TAIL: usize = 0;
const TAIL_SPEED: usize = 1;
pub const SPIKES: usize = 2;
const EYE_X: usize = 3;
const EYE_Y: usize = 4;
/// `Guardian.aiStep`'s `clientSideTailAnimation` and
/// `clientSideSpikesAnimation` (the server's and a client's).
pub fn tail_and_spikes(m: &mut Mob) {
    let moving = m.extra.flag2;
    let in_water = m.in_water;
    // Tail and spikes (clientSideTailAnimation / clientSideSpikesAnimation).
    let a = &mut m.anim;
    let speed = &mut a.v[TAIL_SPEED];
    if !in_water {
        *speed = 2.0;
    } else if moving {
        if *speed < 0.5 {
            *speed = 4.0;
        } else {
            *speed += (0.5 - *speed) * 0.1;
        }
    } else {
        *speed += (0.125 - *speed) * 0.2;
    }
    a.v[TAIL] += a.v[TAIL_SPEED];
    if !in_water {
        a.v[SPIKES] = m.random.next_float();
    } else if moving {
        a.v[SPIKES] += (0.0 - a.v[SPIKES]) * 0.25;
    } else {
        a.v[SPIKES] += (1.0 - a.v[SPIKES]) * 0.06;
    }
}

pub fn attack_duration(m: &Mob) -> i32 {
    if m.species() == Species::ElderGuardian { 60 } else { 80 }
}

/// `GuardianModel.setupAnim`'s eye: it follows `look` (the attack target's
/// eye, else the camera's), from where the guardian faces.
pub fn look_at(m: &mut Mob, look: [f64; 3]) {
    m.anim.v[EYE_Y] = if look[1] - m.eye_y() > 0.0 { 0.0 } else { 1.0 };
    let yaw = m.head_yaw.to_radians();
    let pitch = m.head_pitch.to_radians();
    let view = [-yaw.msin() * pitch.mcos(), yaw.mcos() * pitch.mcos()];
    let d = [m.position.x - look[0], m.position.z - look[2]];
    let len = (d[0] * d[0] + d[1] * d[1]).sqrt().max(1e-9);
    let (dx, dz) = ((d[0] / len) as f32, (d[1] / len) as f32);
    // Vec3.yRot(pi / 2) of the direction from the target.
    let side = [dz, -dx];
    let dot = view[0] * side[0] + view[1] * side[1];
    m.anim.v[EYE_X] = dot.abs().sqrt() * 2.0 * dot.signum();
}

/// Guardian.aiStep's visual attack clock, also used by server clients.
/// Does not run attack goals, movement, damage or random draws.
pub fn client_tick(m: &mut Mob) {
    if m.extra.flag && m.extra.counter2 < attack_duration(m) {
        m.extra.counter2 += 1;
    }
}

/// `GuardianModel.setupAnim`: head, spikes by withdrawal, the eye toward
/// what it looks at, and the tail.
pub fn anim(m: &Mob, s: &State, p: &mut Poses) {
    p.yrot("head", s.y_rot.to_radians());
    p.xrot("head", s.x_rot.to_radians());
    let spikes = m.anim.lerp(SPIKES, s.partial);
    let withdrawal = (1.0 - spikes) * 0.55;
    const X: [f32; 12] = [
        0.0, 0.0, 8.0, -8.0, -8.0, 8.0, 8.0, -8.0, 0.0, 0.0, 8.0, -8.0,
    ];
    const Y: [f32; 12] = [
        -8.0, -8.0, -8.0, -8.0, 0.0, 0.0, 0.0, 0.0, 8.0, 8.0, 8.0, 8.0,
    ];
    const Z: [f32; 12] = [
        8.0, -8.0, 0.0, 0.0, -8.0, -8.0, 8.0, 8.0, 8.0, -8.0, 0.0, 0.0,
    ];
    for i in 0..12 {
        let offset = 1.0 + (s.age * 1.5 + i as f32).mcos() * 0.01 - withdrawal;
        let part = p.get(Key::numbered("spike", i as usize));
        part[0] = X[i] * offset;
        part[1] = 16.0 + Y[i] * offset;
        part[2] = Z[i] * offset;
    }
    let e = p.get("eye");
    e[0] = m.anim.v[EYE_X];
    e[1] = m.anim.v[EYE_Y];
    let tail = m.anim.lerp(TAIL, s.partial);
    p.yrot("tail0", tail.msin() * PI * 0.05);
    p.yrot("tail1", tail.msin() * PI * 0.1);
    p.yrot("tail2", tail.msin() * PI * 0.15);
}

