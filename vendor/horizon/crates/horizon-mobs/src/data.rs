//! What the server says about a mob (`ClientboundSetEntityDataPacket`), by the entity's slots: `defineSynchedData`
//! of each class, in order.
use crate::prelude::*;
use crate::{armadillo, bat, camel, creaking, equine, sniffer, sync};

/// A value, as far as mobs have them.
#[derive(Clone, Copy, Debug)]
pub enum Value {
    Byte(i8),
    /// An int, or the number of a pose, a state, a side or an entry of a registry.
    Int(i32),
    Long(i64),
    Float(f32),
    Bool(bool),
}

/// Whether the species has `AgeableMob`'s two slots (a baby, its age locked).
fn ageable(s: Species) -> bool {
    use Species as S;
    matches!(
        s,
        S::Pig | S::Cow | S::Mooshroom | S::Sheep | S::Chicken | S::Rabbit | S::Horse | S::Donkey | S::Mule | S::ZombieHorse | S::SkeletonHorse
            | S::Llama | S::TraderLlama | S::Goat | S::Panda | S::PolarBear | S::Fox | S::Wolf | S::Cat | S::Ocelot | S::Parrot | S::Bee | S::Turtle
            | S::Armadillo | S::Frog | S::Axolotl | S::Villager | S::WanderingTrader | S::Hoglin | S::Strider | S::Camel | S::CamelHusk | S::Sniffer
            | S::HappyGhast | S::Nautilus | S::ZombieNautilus | S::Squid | S::GlowSquid | S::Dolphin | S::SulfurCube
    )
}

/// Which slot says that it is a baby.
pub fn baby_slot(s: Species) -> Option<u8> {
    use Species as S;
    match s {
        S::Zombie | S::Husk | S::Drowned | S::ZombieVillager | S::ZombifiedPiglin | S::Zoglin => Some(16),
        S::Piglin => Some(17),
        s if ageable(s) => Some(16),
        _ => None,
    }
}

pub fn apply(m: &mut Mob, slot: u8, value: Value) {
    use Species as S;
    let s = m.species();
    if let Value::Bool(b) = value
        && baby_slot(s) == Some(slot)
    {
        let never = matches!(s, S::Parrot | S::Frog | S::WanderingTrader);
        m.extra.age = if b && !never { -1 } else { 0 };
        return;
    }
    let e = &mut m.extra;
    match (slot, value) {
        (0, Value::Byte(flags)) => {
            e.sprinting = flags & 8 != 0;
            if s == S::Drowned {
                e.flag = flags & 16 != 0;
            }
        }
        (6, Value::Int(pose)) => sync::set_pose(m, pose.clamp(0, 17) as u8),
        (7, Value::Int(ticks)) => m.ticks_frozen = ticks,
        (8, Value::Byte(flags)) => m.use_item(flags & 1 != 0, flags & 2 != 0),
        (9, Value::Float(health)) => {
            m.health = health;
            if health > 0.0 {
                m.death_time = 0;
            }
        }
        // Avatar: the main arm and the skin's hidden layers.
        (15, Value::Byte(v)) if s == S::Mannequin => e.left_handed = v == 0,
        (15, Value::Int(v)) if s == S::Mannequin => e.left_handed = v == 0,
        (16, Value::Byte(v)) if s == S::Mannequin => e.hidden_model_parts = !(v as u8),
        (15, Value::Byte(flags)) => {
            m.no_ai = flags & 1 != 0;
            m.extra.left_handed = flags & 2 != 0;
            m.aggressive = flags & 4 != 0;
        }
        _ => own(m, s, slot, value),
    }
}

fn own(m: &mut Mob, s: Species, slot: u8, value: Value) {
    use Species as S;
    let e = &mut m.extra;
    match (s, slot, value) {
        (S::Creeper, 16, Value::Int(dir)) => m.swell_dir = dir,
        (S::Creeper, 17, Value::Bool(charged)) => e.flag = charged,
        (S::Creeper, 18, Value::Bool(true)) => m.swell_dir = 1,
        (S::Guardian | S::ElderGuardian, 16, Value::Bool(moving)) => e.flag2 = moving,
        (S::Guardian | S::ElderGuardian, 17, Value::Int(target)) => (e.counter2, e.flag, e.ints[0]) = (0, target != 0, target),
        (S::Panda, 18, Value::Int(n)) => crate::panda::set_unhappy(m, n),
        (S::Panda, 19, Value::Int(n)) => crate::panda::set_sneeze(m, n),
        (S::Panda, 20, Value::Int(n)) => crate::panda::set_eat(m, n),
        (S::Panda, 21, Value::Byte(gene)) => e.variant = gene.clamp(0, 6) as u8,
        (S::Panda, 22, Value::Byte(gene)) => e.variant2 = gene.clamp(0, 6) as u8,
        (S::Panda, 23, Value::Byte(flags)) => crate::panda::set_flags(m, flags as u8),
        (S::PolarBear, 18, Value::Bool(standing)) => e.flag = standing,
        (S::Bat, 16, Value::Byte(flags)) => bat::set_resting(m, flags & 1 != 0),
        (S::Fox, 19, Value::Byte(flags)) => e.ints[0] = i32::from(flags as u8),
        (S::Sheep, 18, Value::Byte(wool)) => (e.color, e.sheared) = ((wool & 15) as u8, wool & 16 != 0),
        (S::SnowGolem, 16, Value::Byte(flags)) => e.sheared = flags & 16 == 0,
        (S::Bogged, 16, Value::Bool(sheared)) => e.sheared = sheared,
        (S::Pig | S::Strider, 18, Value::Int(total)) => (e.counter, e.counter2) = (0, total),
        (S::Strider, 19, Value::Bool(cold)) => e.flag = cold,
        (S::Piglin, 18, Value::Bool(charging)) => e.flag = charging,
        (S::Piglin, 19, Value::Bool(dancing)) => e.scratch[0] = i32::from(dancing),
        (S::Wolf | S::Cat | S::Parrot, 18, Value::Byte(flags)) => (e.sitting_pose, e.tame) = (flags & 1 != 0, flags & 4 != 0),
        (S::Cat, 21, Value::Bool(lying)) => e.flag = lying,
        (S::Cat, 22, Value::Bool(relaxing)) => e.relax_one = relaxing,
        (S::Wolf, 20, Value::Bool(begging)) => e.flag = begging,
        (S::Wolf, 21, Value::Int(c)) | (S::Cat, 23, Value::Int(c)) => e.color = (c & 15) as u8,
        (S::Wolf, 22, Value::Long(end)) => e.anger = i32::from(end > 0),
        (S::Slime | S::MagmaCube | S::SulfurCube, 18, Value::Int(size)) => e.size = size.clamp(1, 127),
        (S::SulfurCube, 19, Value::Int(fuse)) => e.counter2 = fuse.max(-1) + 1,
        (S::Phantom, 16, Value::Int(size)) => e.size = size.clamp(0, 64),
        (S::Enderman, 16, Value::Int(state)) => e.carried = (state > 0).then_some(state),
        (S::Enderman, 17, Value::Bool(creepy)) => e.flag = creepy,
        (S::Enderman, 18, Value::Bool(stared)) => e.flag2 = stared,
        (S::Warden, 16, Value::Int(anger)) => e.anger = anger,
        (S::Sniffer, 18, Value::Int(state)) => sniffer::set_state(m, state.clamp(0, 6) as u8),
        (S::Armadillo, 18, Value::Int(state)) => armadillo::set_state(m, state.clamp(0, 3) as u8),
        (S::Goat, 19, Value::Bool(has)) => e.lost_horns[0] = !has,
        (S::Goat, 20, Value::Bool(has)) => e.lost_horns[1] = !has,
        (S::Shulker, 16, Value::Int(face)) => e.variant3 = face.clamp(0, 5) as u8,
        (S::Shulker, 17, Value::Byte(peek)) => e.counter = i32::from(peek),
        (S::Shulker, 18, Value::Byte(color)) => e.color = color as u8,
        (S::Camel | S::CamelHusk, 19, Value::Bool(dashing)) => camel::set_dashing(m, dashing),
        (S::Camel | S::CamelHusk, 20, Value::Long(tick)) => camel::set_synced_pose_tick(m, tick),
        (S::Vex, 16, Value::Byte(flags)) => e.flag = flags & 1 != 0,
        (S::GlowSquid, 18, Value::Int(ticks)) => e.counter = ticks,
        (S::Creaking, 16, Value::Bool(can_move)) => e.flag2 = !can_move,
        (S::Creaking, 17, Value::Bool(active)) => e.flag = active,
        (S::Creaking, 18, Value::Bool(true)) => creaking::set_tearing_down(m),
        (S::Allay, 16, Value::Bool(dancing)) => e.flag = dancing,
        (S::Axolotl, 19, Value::Bool(dead)) => e.axolotl.playing_dead = dead,
        (S::CopperGolem, 17, Value::Int(state)) => e.variant3 = state.clamp(0, 4) as u8,
        (S::Donkey | S::Mule | S::Llama | S::TraderLlama, 19, Value::Bool(chested)) => e.chested = chested,
        (S::Bee, 18, Value::Byte(flags)) => e.bee.flags = flags,
        (S::Bee, 19, Value::Long(end)) => e.bee.anger_end = end,
        (S::Salmon, 17, Value::Int(v)) => e.variant = v.clamp(0, 2) as u8,
        (S::Pufferfish, 17, Value::Int(state)) => e.size = state.clamp(0, 2),
        (S::Ghast, 16, Value::Bool(charging)) => e.flag = charging,
        (S::Wither, 16..=18, Value::Int(id)) => e.ints[usize::from(slot - 16)] = id,
        (S::Wither, 19, Value::Int(ticks)) => e.counter = ticks.max(0),
        (s, 18, Value::Byte(flags)) if equine::grazes(s) => equine::set_flags(m, flags as u8),
        (S::Zombie | S::Husk, 18, Value::Bool(converting)) | (S::Skeleton, 16, Value::Bool(converting)) | (S::ZombieVillager, 19, Value::Bool(converting)) => e.counter2 = i32::from(converting),
        (S::Villager | S::WanderingTrader, 18, Value::Int(ticks)) => e.ints[0] = ticks,
        (S::Hoglin, 18, Value::Bool(immune)) | (S::Piglin | S::PiglinBrute, 16, Value::Bool(immune)) => e.flag2 = immune,
        (S::Blaze, 16, Value::Byte(flags)) => e.flag = flags & 1 != 0,
        (S::Turtle, 18, Value::Bool(has_egg)) => e.flag = has_egg,
        (S::Turtle, 19, Value::Bool(laying)) => e.flag2 = laying,
        (S::Pillager | S::Vindicator | S::Evoker | S::Illusioner | S::Ravager | S::Witch, 16, Value::Bool(celebrating)) => e.celebrating = celebrating,
        (S::Pillager, 17, Value::Bool(charging)) => e.flag = charging,
        (S::Witch, 17, Value::Bool(drinking)) => e.flag = drinking,
        (S::HappyGhast, 18, Value::Bool(holder)) => e.scratch[1] = i32::from(holder),
        (S::HappyGhast, 19, Value::Bool(still)) => e.counter = i32::from(still),
        (S::Evoker | S::Illusioner, 17, Value::Byte(spell)) => e.variant2 = spell.max(0) as u8,
        _ => {}
    }
}
