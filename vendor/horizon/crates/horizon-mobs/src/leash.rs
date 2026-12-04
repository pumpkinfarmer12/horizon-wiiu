//! Where leads hang (`Leashable`), in blocks from the mob's feet before its body turns them.
use crate::prelude::*;
use crate::equine;

/// `EntityDimensions.eyeHeight` unless a type says otherwise.
fn eye(m: &Mob) -> f64 {
    f64::from(m.height() * 0.85)
}

/// `Entity.getLeashOffset` of every species.
pub fn offset(m: &Mob) -> [f64; 3] {
    use Species as S;
    let (eye, wide) = (eye(m), f64::from(m.width * m.model_scale() * if m.is_baby() { 0.5 } else { 1.0 }));
    match m.species() {
        s if equine::is_llama(s) => [0.0, 0.75 * eye, wide * 0.5],
        S::Camel | S::CamelHusk => crate::camel::leash_offset(m),
        S::Allay => [0.0, eye * 0.6, wide * 0.1],
        S::Bee => [0.0, eye * 0.5, wide * 0.2],
        S::CopperGolem => [0.0, eye * 0.75, 0.0],
        S::SulfurCube => [0.0, f64::from(m.height()) * 0.5, 0.0],
        S::HappyGhast => [0.0; 3],
        s => {
            let up = match s {
                S::Wolf | S::Pig | S::Rabbit | S::Strider => 0.6,
                S::IronGolem => 0.875,
                S::SnowGolem => 0.75,
                S::Fox => 0.55,
                S::Parrot | S::Ocelot => 0.5,
                _ => 1.0,
            };
            [0.0, eye * up, wide * 0.4]
        }
    }
}

/// `Leashable.createQuadLeashOffsets`: around something this size, front-left first.
pub fn four(width: f32, height: f32, front: f64, front_back: f64, left_right: f64, up: f64) -> [[f64; 3]; 4] {
    let (w, y) = (f64::from(width), up * f64::from(height));
    let (front, along, across) = (front * w, front_back * w, left_right * w);
    [[-across, y, along + front], [-across, y, -along + front], [across, y, -along + front], [across, y, along + front]]
}

/// `Leashable.getQuadLeashOffsets`, of those a happy ghast carries by four leads.
pub fn quad(m: &Mob) -> Option<[[f64; 3]; 4]> {
    use Species as S;
    let (front, front_back, left_right, up) = match m.species() {
        S::Donkey | S::Mule | S::ZombieHorse => (0.04, 0.41, 0.18, 0.73),
        S::Camel | S::CamelHusk => (0.02, 0.48, 0.25, 0.82),
        S::Sniffer => (-0.01, 0.63, 0.38, 1.15),
        S::Horse | S::SkeletonHorse => (0.04, 0.52, 0.23, 0.87),
        _ => return None,
    };
    Some(four(m.width, m.height(), front, front_back, left_right, up))
}

/// `Entity.getQuadLeashHolderOffsets`.
pub fn holder(m: &Mob) -> Option<[[f64; 3]; 4]> {
    match m.species() {
        Species::HappyGhast => Some(four(m.width, m.height(), -0.03125, 0.4375, 0.46875, 0.03125)),
        Species::Ghast => Some(four(m.width, m.height(), 0.0, 0.5, 0.5, 0.0)),
        _ => None,
    }
}
