use crate::prelude::*;

const SQUISH: usize = 0;
const TARGET_SQUISH: usize = 1;
/// `AbstractCubeMob.tick` on a client of a server: the squish scale (`oSquish`,
/// the step toward `targetSquish`, the land and takeoff targets, then
/// `decreaseSquish`) and the landing splash follow the on-ground flag the
/// server sends. The squish sound stays the server's broadcast.
pub fn client_tick(m: &mut Mob, events: &mut Vec<MobEvent>) {
    if m.species() == Species::SulfurCube {
        super::sulfur_cube::client_tick(m);
    }
    // `AbstractCubeMob.tick`: `oSquish = squish`, then squish toward the target.
    m.anim.vo[SQUISH] = m.anim.v[SQUISH];
    m.anim.v[SQUISH] += (m.anim.v[TARGET_SQUISH] - m.anim.v[SQUISH]) * 0.5;
    let was = m.extra.flag2;
    if m.on_ground && !was {
        events.push(MobEvent::Landed(m.extra.size));
        m.anim.v[TARGET_SQUISH] = -0.5;
    } else if !m.on_ground && was {
        m.anim.v[TARGET_SQUISH] = 1.0;
    }
    m.extra.flag2 = m.on_ground;
    // `AbstractCubeMob.decreaseSquish`; `MagmaCube` multiplies by 0.9.
    m.anim.v[TARGET_SQUISH] *= if m.species() == Species::MagmaCube {
        0.9
    } else {
        0.6
    };
}

/// MagmaCubeModel.setupAnim (slimes have no animation).
pub fn anim(m: &Mob, s: &State, p: &mut Poses) {
    if m.species() == Species::MagmaCube {
        let squish = m.anim.lerp(SQUISH, s.partial).max(0.0);
        for i in 0..8 {
            p.get(Key::numbered("cube", i as usize))[1] = -((4 - i) as f32) * squish * 1.7;
        }
    }
}

/// AbstractCubeMobRenderer.scale: size with squash and stretch.
pub fn scale(m: &Mob, alpha: f32) -> glam::Mat4 {
    let size = m.extra.size.max(1) as f32;
    let squish = m.anim.lerp(SQUISH, alpha) / (size * 0.5 + 1.0);
    let w = 1.0 / (squish + 1.0);
    let mut t = glam::Mat4::IDENTITY;
    if m.species() == Species::Slime {
        t = glam::Mat4::from_scale(glam::Vec3::splat(0.999))
            * glam::Mat4::from_translation(glam::Vec3::new(0.0, 0.001, 0.0));
    }
    t * glam::Mat4::from_scale(glam::Vec3::new(w * size, 1.0 / w * size, w * size))
}

