use crate::prelude::*;

pub const INVULNERABLE: i32 = 220;
/// `WitherBoss.aiStep` on a client that is not the server: the side heads
/// turn toward the targets of the synched data (`DATA_TARGET_B` and `_C`:
/// where their eyes are is in `targets`).
pub fn client_tick(m: &mut Mob) {
    m.anim.vo = m.anim.v;
    turn_heads(m);
}

/// The side heads turn toward their targets, else back to the body.
fn turn_heads(m: &mut Mob) {
    for i in 0..2 {
        match m.extra.targets[i + 1] {
            Some(p) => {
                let h = head_pos(m, i + 1);
                let (xd, yd, zd) = (p[0] - h[0], p[1] - h[1], p[2] - h[2]);
                let sd = (xd * xd + zd * zd).sqrt();
                let y_rot = crate::atan2_degrees(zd, xd) - 90.0;
                let x_rot = -crate::atan2_degrees(yd, sd);
                m.anim.v[2 + i] = head_rotlerp(m.anim.v[2 + i], x_rot, 40.0);
                m.anim.v[i] = head_rotlerp(m.anim.v[i], y_rot, 10.0);
            }
            None => m.anim.v[i] = head_rotlerp(m.anim.v[i], m.body_yaw, 10.0),
        }
    }
}

/// `WitherBoss.rotlerp`: turn at most `max` degrees toward `b`, the result
/// not wrapped (unlike `MoveControl.rotlerp`, which keeps it in 0..360).
fn head_rotlerp(a: f32, b: f32, max: f32) -> f32 {
    a + crate::wrap(b - a).clamp(-max, max)
}

pub fn head_pos(m: &Mob, i: usize) -> [f64; 3] {
    if i == 0 {
        return [m.position.x, m.position.y + 3.0, m.position.z];
    }
    let a = (m.body_yaw + 180.0 * (i as f32 - 1.0)).to_radians();
    [
        m.position.x + f64::from(a.mcos()) * 1.3,
        m.position.y + 2.2,
        m.position.z + f64::from(a.msin()) * 1.3,
    ]
}

/// `WitherBossModel.setupAnim`.
pub fn anim(m: &Mob, s: &State, p: &mut Poses) {
    let body =
        m.previous_body_yaw + crate::wrap(m.body_yaw - m.previous_body_yaw) * s.partial;
    for (i, head) in ["right_head", "left_head"].into_iter().enumerate() {
        let y = m.anim.lerp(i, s.partial);
        let x = m.anim.lerp(2 + i, s.partial);
        p.yrot(head, (y - body).to_radians());
        p.xrot(head, x.to_radians());
    }
    let anim = (s.age * 0.1).mcos();
    let rib = (0.065 + 0.05 * anim) * std::f32::consts::PI;
    p.xrot("ribcage", rib);
    let tail = p.get("tail");
    tail[0] = -2.0;
    tail[1] = 6.9 + rib.mcos() * 10.0;
    tail[2] = -0.5 + rib.msin() * 10.0;
    p.xrot("tail", (0.265 + 0.1 * anim) * std::f32::consts::PI);
    p.yrot("center_head", s.y_rot.to_radians());
    p.xrot("center_head", s.x_rot.to_radians());
}

/// `WitherBossRenderer.scale`: twice the model, smaller while charging.
pub fn scale(m: &Mob, alpha: f32) -> f32 {
    let mut s = 2.0;
    if m.extra.counter > 0 {
        s -= (m.extra.counter as f32 - alpha) / INVULNERABLE as f32 * 0.5;
    }
    s
}

pub fn powered(m: &Mob) -> bool {
    m.health <= m.max_health / 2.0
}

