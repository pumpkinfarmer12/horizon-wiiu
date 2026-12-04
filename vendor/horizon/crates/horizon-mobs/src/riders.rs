//! Where riders sit on a mob (`EntityAttachments`), from its feet, before its body turns it.
use crate::prelude::*;
use crate::{camel, equine};

/// `EntityType`'s passenger attachment, for the passenger at `index` of `count`.
pub fn passenger(v: &Mob, index: usize, count: usize, animal: bool) -> [f64; 3] {
    let s = f64::from(v.model_scale());
    let [x, y, z] = attachment(v, index, count, animal);
    let rear = equine::rear_offset(v);
    [x * s + rear[0], y * s + rear[1], z * s + rear[2]]
}

fn pt(x: f32, y: f32, z: f32) -> [f64; 3] {
    [x, y, z].map(f64::from)
}
fn up(y: f32) -> [f64; 3] {
    pt(0.0, y, 0.0)
}

/// `EntityTypes.HAPPY_GHAST`: four seats at the corners of its back.
const SEATS: [[f32; 3]; 4] = [[0.0, 4.0, 1.7], [-1.7, 4.0, 0.0], [0.0, 4.0, -1.7], [1.7, 4.0, 0.0]];

fn attachment(v: &Mob, index: usize, count: usize, animal: bool) -> [f64; 3] {
    let baby = v.is_baby();
    let top = [0.0, f64::from(v.height() / v.model_scale()), 0.0];
    if v.avatar() {
        return top;
    }
    match v.species() {
        Species::Chicken => pt(0.0, 0.7, -0.1),
        Species::Spider => up(0.765),
        Species::Ravager => pt(0.0, 2.2625, -0.0625),
        Species::Horse => up(1.44375),
        Species::Donkey => up(1.1125),
        Species::Mule => up(1.2125),
        Species::SkeletonHorse | Species::ZombieHorse => up(1.31875),
        Species::Pig if baby => up(0.5),
        Species::Pig => up(0.86875),
        // `Hoglin.BABY_DIMENSIONS` and `EntityType.HOGLIN`.
        Species::Hoglin if baby => up(0.875),
        Species::Hoglin => up(1.49375),
        Species::Zoglin if !baby => up(1.49375),
        Species::Nautilus | Species::ZombieNautilus => up(1.1375),
        Species::Camel | Species::CamelHusk => camel::passenger(v, index, count, animal),
        // The rest of the `passengerAttachments(...)` in `EntityTypes`. The
        // humanoids' babies carry their own dimensions (the default below).
        Species::Cat => up(0.5125),
        Species::Cow | Species::Mooshroom => up(1.36875),
        Species::Sheep => up(1.2375),
        Species::Goat => up(1.1125),
        Species::Ocelot => up(0.6375),
        Species::Parrot => up(0.4625),
        Species::Phantom => up(0.3375),
        Species::Vex => up(0.7375),
        Species::Guardian => up(0.975),
        Species::ElderGuardian => up(2.350625),
        Species::Endermite | Species::Silverfish => up(0.2375),
        Species::Enderman => up(2.80625),
        Species::Ghast => up(4.0625),
        Species::HappyGhast => SEATS[index.min(3)].map(f64::from),
        Species::Warden => up(3.15),
        Species::Sniffer => up(2.09375),
        Species::Fox => pt(0.0, 0.6375, -0.25),
        Species::Frog => pt(0.0, 0.375, -0.25),
        Species::Llama | Species::TraderLlama => pt(0.0, 1.37, -0.3),
        Species::Turtle => pt(0.0, 0.55625, -0.25),
        Species::Wolf => pt(0.0, 0.81875, -0.0625),
        Species::Witch => up(2.2625),
        Species::Evoker | Species::Illusioner | Species::Pillager | Species::Vindicator => up(2.0),
        Species::ZombifiedPiglin if !baby => up(2.0),
        Species::Zombie | Species::Drowned | Species::Piglin | Species::PiglinBrute if !baby => {
            up(2.0125)
        }
        Species::Husk if !baby => up(2.075),
        Species::ZombieVillager if !baby => up(2.125),
        _ => top,
    }
}

/// How far below where it sits a rider's feet are (`EntityAttachment.VEHICLE`).
pub fn vehicle(r: &Mob, vehicle_width: f32) -> f64 {
    unscaled_vehicle_attachment(r, vehicle_width) * f64::from(r.model_scale())
}

fn unscaled_vehicle_attachment(r: &Mob, vehicle_width: f32) -> f64 {
    use Species as S;
    // Avatar.DEFAULT_VEHICLE_ATTACHMENT.
    if r.avatar() {
        return f64::from(0.6_f32);
    }
    // `Spider.getVehicleAttachmentPoint` and `CaveSpider.getVehicleAttachmentPoint`:
    // a vehicle no wider than the rider takes the spider's fixed seat, and a
    // wider one the type's default. A cave spider's super call reaches the
    // spider's rule, which then sees the same width and takes the default too.
    if vehicle_width <= r.width {
        match r.species() {
            S::CaveSpider => return 0.21875,
            S::Spider => return 0.3125,
            _ => {}
        }
    }
    match r.species() {
        S::Zombie | S::Husk | S::Drowned if r.is_baby() => 0.1875,
        S::ZombieVillager if r.is_baby() => 0.125,
        // `Piglin.BABY_DIMENSIONS`' vehicle attachment.
        S::Piglin if r.is_baby() => 0.1875,
        S::Zombie
        | S::Husk
        | S::Drowned
        | S::ZombieVillager
        | S::ZombifiedPiglin
        | S::Piglin
        | S::PiglinBrute
        | S::Skeleton
        | S::Stray
        | S::Bogged
        | S::Parched => f64::from(0.7_f32),
        S::WitherSkeleton => f64::from(0.875_f32),
        // `ridingOffset(0.5F)` and kin: a negative seat offset lifts the rider.
        S::Ghast | S::HappyGhast => f64::from(-0.5_f32),
        S::Allay | S::Vex => f64::from(-0.04_f32),
        S::Phantom => f64::from(0.125_f32),
        S::Giant => f64::from(3.75_f32),
        S::Pillager | S::Vindicator | S::Evoker | S::Illusioner => f64::from(0.6_f32),
        _ => 0.0,
    }
}
