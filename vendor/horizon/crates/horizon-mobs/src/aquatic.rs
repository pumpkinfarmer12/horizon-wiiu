use crate::prelude::*;

const TENTACLE_MOVEMENT: usize = 0;
pub const TENTACLE_ANGLE: usize = 1;
const X_BODY_ROT: usize = 2;
const Z_BODY_ROT: usize = 3;
const TENTACLE_SPEED: usize = 4;
const ROTATE_SPEED: usize = 5;
/// Squid.handleEntityEvent(19): begin the next server-synchronised tentacle cycle.
pub fn squid_cycle_event(m: &mut Mob) {
    if matches!(m.species(), Species::Squid | Species::GlowSquid) {
        m.anim.v[TENTACLE_MOVEMENT] = 0.0;
    }
}

/// Squid.aiStep also runs on remote entities: animate from packet velocity,
/// without running goals or replacing that velocity with the server's movement vector.
/// A glow squid's own `aiStep` follows it (the dark timer and the glow).
pub fn squid_client_step(m: &mut Mob, events: &mut Vec<MobEvent>) {
    if matches!(m.species(), Species::Squid | Species::GlowSquid) {
        m.anim.vo = m.anim.v;
        squid_step(m);
    }
    if m.species() == Species::GlowSquid {
        // GlowSquid.aiStep: the dark timer and the glow.
        m.extra.counter = (m.extra.counter - 1).max(0);
        let (w, h) = (f64::from(m.width), f64::from(m.height()));
        let r = &mut m.random;
        let mut of = |size: f64| size * f64::from((2.0 * r.next_float() - 1.0) * 0.6);
        let (x, z) = (of(w), of(w));
        let y = h * f64::from(m.random.next_float());
        events.push(MobEvent::Particle("glow", [m.position.x + x, m.position.y + y, m.position.z + z], [0.0; 3]));
    }
}

fn squid_step(m: &mut Mob) {
    let v = &mut m.anim.v;
    v[TENTACLE_MOVEMENT] = (v[TENTACLE_MOVEMENT] + v[TENTACLE_SPEED]).min(PI * 2.0);
    if m.in_water {
        if v[TENTACLE_MOVEMENT] < PI {
            let scale = v[TENTACLE_MOVEMENT] / PI;
            v[TENTACLE_ANGLE] = (scale * scale * PI).msin() * PI * 0.25;
            if scale > 0.75 {
                v[ROTATE_SPEED] = 1.0;
            } else {
                v[ROTATE_SPEED] *= 0.8;
            }
        } else {
            v[TENTACLE_ANGLE] = 0.0;
            v[ROTATE_SPEED] *= 0.99;
        }
        let mv = m.velocity;
        let horizontal = (mv.x * mv.x + mv.z * mv.z).sqrt();
        m.body_yaw += (-crate::atan2_degrees(mv.x, mv.z) - m.body_yaw) * 0.1;
        m.yaw = m.body_yaw;
        v[Z_BODY_ROT] += PI * v[ROTATE_SPEED] * 1.5;
        v[X_BODY_ROT] += (-crate::atan2_degrees(horizontal, mv.y) - v[X_BODY_ROT]) * 0.1;
    } else {
        v[TENTACLE_ANGLE] = v[TENTACLE_MOVEMENT].msin().abs() * PI * 0.25;
        v[X_BODY_ROT] += (-90.0 - v[X_BODY_ROT]) * 0.02;
    }
}

/// Model animation for the water mobs.
pub fn anim(m: &Mob, s: &State, p: &mut Poses) {
    use Species as S;
    let amp = if m.in_water { 1.0 } else { 1.5 };
    match m.species() {
        S::Squid | S::GlowSquid => {
            let angle = m.anim.lerp(TENTACLE_ANGLE, s.partial);
            for i in 0..8 {
                p.xrot(Key::numbered("tentacle", i as usize), angle);
            }
        }
        S::Cod => p.yrot("tail_fin", -amp * 0.45 * (0.6 * s.age).msin()),
        // TadpoleModel: a stronger tail swing out of water.
        S::Tadpole => {
            let a = if m.in_water { 1.0 } else { 1.5 };
            p.yrot("tail", -a * 0.25 * (0.3 * s.age).msin())
        }
        S::TropicalFish => p.yrot("tail", -amp * 0.45 * (0.6 * s.age).msin()),
        S::Salmon => {
            let (a, k) = if m.in_water {
                (1.0, 1.0)
            } else {
                (1.3, 1.7)
            };
            p.yrot("body_back", -a * 0.25 * (k * 0.6 * s.age).msin());
        }
        S::Pufferfish => {
            let fin = 0.2 - 0.4 * (s.age * 0.2).msin();
            if p.has("right_blue_fin") {
                p.zrot("right_blue_fin", -fin);
                p.zrot("left_blue_fin", fin);
            } else {
                p.zrot("right_fin", -fin);
                p.zrot("left_fin", fin);
            }
        }
        S::Dolphin => {
            p.xrot("body", s.x_rot.to_radians());
            p.yrot("body", s.y_rot.to_radians());
            let moving = m.velocity.x * m.velocity.x + m.velocity.z * m.velocity.z > 1.0e-7;
            if moving {
                p.get("body")[3] += -0.05 - 0.05 * (s.age * 0.3).mcos();
                p.xrot("tail", -0.1 * (s.age * 0.3).mcos());
                p.xrot("tail_fin", -0.2 * (s.age * 0.3).mcos());
            }
        }
        _ => {}
    }
}

/// Renderer setupRotations for the water mobs (replacing or extending the default).
pub fn rotations(m: &Mob, alpha: f32, body: f32) -> Option<glam::Mat4> {
    use Species as S;
    let age = m.age as f32 + alpha;
    match m.species() {
        S::Squid | S::GlowSquid => {
            let baby = m.is_baby();
            let x = m.anim.lerp(X_BODY_ROT, alpha);
            let z = m.anim.lerp(Z_BODY_ROT, alpha);
            Some(
                glam::Mat4::from_translation(glam::Vec3::new(
                    0.0,
                    if baby { 0.25 } else { 0.5 },
                    0.0,
                )) * glam::Mat4::from_rotation_y((180.0 - body).to_radians())
                    * glam::Mat4::from_rotation_x(x.to_radians())
                    * glam::Mat4::from_rotation_y(z.to_radians())
                    * glam::Mat4::from_translation(glam::Vec3::new(
                        0.0,
                        if baby { -0.6 } else { -1.2 },
                        0.0,
                    )),
            )
        }
        S::Cod | S::Salmon | S::TropicalFish => {
            let (a, k) = if m.species() == S::Salmon && !m.in_water {
                (1.3, 1.7)
            } else {
                (1.0, 1.0)
            };
            let mut t = glam::Mat4::from_rotation_y((180.0 - body).to_radians())
                * glam::Mat4::from_rotation_y((a * 4.3 * (k * 0.6 * age).msin()).to_radians());
            if !m.in_water {
                let off = if m.species() == S::Cod {
                    glam::Vec3::new(0.1, 0.1, -0.1)
                } else {
                    glam::Vec3::new(0.2, 0.1, 0.0)
                };
                t *= glam::Mat4::from_translation(off) * glam::Mat4::from_rotation_z(PI / 2.0);
            }
            Some(t)
        }
        S::Pufferfish => Some(
            glam::Mat4::from_translation(glam::Vec3::new(0.0, (age * 0.05).mcos() * 0.08, 0.0))
                * glam::Mat4::from_rotation_y((180.0 - body).to_radians()),
        ),
        _ => None,
    }
}

/// Pufferfish.getScale by puff state (the dimensions scale with it).
/// `Salmon.Variant.boundingBoxScale`: SMALL 0.5, MEDIUM 1.0, LARGE 1.5.
pub fn salmon_scale(variant: u8) -> f32 {
    match variant {
        0 => 0.5,
        2 => 1.5,
        _ => 1.0,
    }
}

pub fn puff_scale(state: i32) -> f64 {
    match state {
        0 => 0.5,
        1 => 0.7,
        _ => 1.0,
    }
}

/// `GlowSquid.setDarkTicks`: a server sends it to its clients as synched data.
pub fn set_dark_ticks(m: &mut Mob, ticks: i32) {
    m.extra.counter = ticks;
}

