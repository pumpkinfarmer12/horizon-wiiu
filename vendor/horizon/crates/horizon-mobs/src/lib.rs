//! How mobs move, as the game's own client has them move: `EntityModel.setupAnim` of every model, the clocks
//! behind it that a client ticks itself, and how the renderers turn and stretch the whole model.
//!
//! Taken from `horizon-client/src/mobs/`, with only what a client of a server needs: what a mob *is* comes in by
//! [`data::apply`], [`sync::entity_event`] and [`Mob::tick`], and [`pose`] works out a model's parts.

pub mod allay;
pub mod anim;
pub mod aquatic;
pub mod armadillo;
pub mod axolotl;
pub mod bat;
pub mod bee;
pub mod body_anim;
pub mod breeze;
pub mod camel;
pub mod copper_golem;
pub mod creaking;
pub mod cube;
pub mod data;
pub mod enderman;
pub mod equine;
pub mod farm;
pub mod fox;
pub mod frog;
pub mod goat;
pub mod golem;
pub mod guardian;
pub mod happy_ghast;
pub mod illager;
pub mod keyframes;
pub mod leash;
pub mod mob;
pub mod nautilus;
pub mod nether;
pub mod panda;
pub mod parrot;
pub mod phantom;
pub mod piglin;
pub mod polar_bear;
pub mod poses;
pub mod rabbit;
pub mod ravager;
pub mod riders;
pub mod shulker;
pub mod sniffer;
pub mod spear;
pub mod species;
pub mod stance;
pub mod sulfur_cube;
pub mod sync;
pub mod tame;
pub mod undead;
pub mod vex;
pub mod villager;
pub mod warden;
pub mod witch;
pub mod wither;

pub use keyframes::{Animation, Animations};
pub use mob::{Held, Mob, MobEvent, UseAnimation};
pub use poses::{Key, Poses};
pub use species::{Anim, Species};

/// What every file here starts from.
mod prelude {
    pub use crate::anim::{State, quadruped};
    pub use crate::keyframes::{AnimationState, Animations};
    pub use crate::mob::{ArmPose, Mob, MobEvent, UseAnimation, application_order};
    pub use crate::poses::{Key, Mth, Poses};
    pub use crate::species::{Anim, Species};
    pub use crate::wrap;
    pub use std::f32::consts::{FRAC_PI_6, PI};
}

/// `Mth.wrapDegrees`.
pub fn wrap(a: f32) -> f32 {
    let mut a = a % 360.0;
    if a >= 180.0 {
        a -= 360.0;
    }
    if a < -180.0 {
        a += 360.0;
    }
    a
}

/// `EntityModel.setupAnim`: `poses` holds the model at rest, and then as the mob holds it.
pub fn pose(m: &Mob, partial: f32, animations: &Animations, poses: &mut Poses) -> anim::State {
    let s = anim::state(m, partial);
    anim::vanilla_setup(m, &s, poses, animations);
    s
}

/// `Mth.atan2` in degrees.
pub fn atan2_degrees(a: f64, b: f64) -> f32 {
    a.atan2(b).to_degrees() as f32
}
pub(crate) fn cos(a: f64) -> f64 {
    a.cos()
}
pub(crate) fn acos(a: f64) -> f64 {
    a.acos()
}
