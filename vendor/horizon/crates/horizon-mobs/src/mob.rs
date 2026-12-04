//! A mob as a client knows it: what the server said, and the clocks it ticks itself.
use crate::keyframes::AnimationState;
use crate::species::{self, Anim, Species};
use crate::{aquatic, bat, bee, camel, cube, farm, fox, guardian, panda, parrot, piglin, polar_bear, rabbit, spear, sync, tame, wither, wrap};
use glam::DVec3;

/// `HumanoidModel.ArmPose`
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ArmPose {
    Empty,
    Item,
    Block,
    Bow,
    CrossbowHold,
    CrossbowCharge,
    ThrowTrident,
    TootHorn,
    Spyglass,
    Spear,
    Brush,
}
impl ArmPose {
    pub fn two_handed(self) -> bool {
        matches!(self, Self::Bow | Self::CrossbowHold | Self::CrossbowCharge)
    }
    /// The other hand's pose gives way to this one.
    pub fn affects_offhand(self) -> bool {
        self.two_handed() || self == Self::ThrowTrident
    }
}
/// The order `HumanoidModel.setupAnim` poses the arms in, without one whose pose gives way: `true` is right.
pub fn application_order(right: ArmPose, left: ArmPose) -> [Option<bool>; 2] {
    if left.two_handed() {
        [Some(true), (!right.affects_offhand()).then_some(false)]
    } else {
        [Some(false), (!left.affects_offhand()).then_some(true)]
    }
}

/// `ItemUseAnimation`
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UseAnimation {
    #[default]
    None,
    Eat,
    Drink,
    Block,
    Bow,
    Trident,
    Crossbow,
    Spyglass,
    TootHorn,
    Brush,
    Spear,
}

/// An item as far as a hand cares: its name if poses depend on it, or [`OTHER`].
pub type Held = Option<&'static str>;
pub const OTHER: &str = "minecraft:stick";

/// What a hand with an item is like. `key` has no namespace.
pub fn held(key: &str) -> &'static str {
    const KNOWN: [&str; 24] = [
        "minecraft:bow", "minecraft:crossbow", "minecraft:trident", "minecraft:shield", "minecraft:spyglass", "minecraft:goat_horn",
        "minecraft:brush", "minecraft:potion", "minecraft:splash_potion", "minecraft:lingering_potion", "minecraft:milk_bucket",
        "minecraft:ominous_bottle", "minecraft:honey_bottle", "minecraft:wooden_spear", "minecraft:stone_spear", "minecraft:copper_spear",
        "minecraft:iron_spear", "minecraft:golden_spear", "minecraft:diamond_spear", "minecraft:netherite_spear", "minecraft:wolf_armor",
        "minecraft:carved_pumpkin", "minecraft:elytra", "minecraft:fishing_rod",
    ];
    KNOWN.iter().find(|k| &k[10..] == key).copied().unwrap_or(OTHER)
}

/// How an item is used (`Item.getUseAnimation`).
pub fn use_animation(item: &str) -> UseAnimation {
    match item {
        "minecraft:shield" => UseAnimation::Block,
        "minecraft:bow" => UseAnimation::Bow,
        "minecraft:trident" => UseAnimation::Trident,
        "minecraft:crossbow" => UseAnimation::Crossbow,
        "minecraft:spyglass" => UseAnimation::Spyglass,
        "minecraft:goat_horn" => UseAnimation::TootHorn,
        "minecraft:brush" => UseAnimation::Brush,
        "minecraft:potion" | "minecraft:milk_bucket" | "minecraft:ominous_bottle" | "minecraft:honey_bottle" => UseAnimation::Drink,
        i if i.ends_with("_spear") => UseAnimation::Spear,
        _ => UseAnimation::None,
    }
}

/// What happens to a mob that makes a sound or particles, by a client's own doing.
#[derive(Clone, Debug)]
pub enum MobEvent {
    /// A sound at the mob: its name, volume and pitch.
    Sound(&'static str, f32, f32),
    /// One particle: which, where, and its way.
    Particle(&'static str, [f64; 3], [f64; 3]),
    /// A slime lands: how many particles there are for its size.
    Landed(i32),
    /// A warden digs.
    Digs,
}

/// Java's `Random`, for what each client may do differently.
#[derive(Clone, Debug, Default)]
pub struct Random(u32);
impl Random {
    pub fn new(seed: i32) -> Random {
        Random((seed as u32).wrapping_mul(0x9E37_79B9) | 1)
    }
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }
    pub fn below(&mut self, n: i32) -> i32 {
        (self.next() >> 1) as i32 % n.max(1)
    }
    pub fn next_float(&mut self) -> f32 {
        (self.next() >> 8) as f32 / 16_777_216.0
    }
}

/// Client-side animation clocks advanced each tick.
#[derive(Clone, Debug, Default)]
pub struct AnimState {
    pub attack_anim: f32,
    pub attack_anim_o: f32,
    pub flap: f32,
    pub flap_o: f32,
    pub flap_speed: f32,
    pub flap_speed_o: f32,
    pub flapping: f32,
    /// Generic per-species keyframe animation states.
    pub states: [AnimationState; 6],
    /// Per-species animation values (tail wag, squid tentacles, squish...) with their previous-tick copies for
    /// interpolation.
    pub v: [f32; 8],
    pub vo: [f32; 8],
}
impl AnimState {
    /// Interpolated value `i` at the render partial tick.
    pub fn lerp(&self, i: usize, partial: f32) -> f32 {
        self.vo[i] + (self.v[i] - self.vo[i]) * partial
    }
}

/// `LivingEntity.swimAmount` and the render state the swimming pose reads.
#[derive(Clone, Copy, Debug, Default)]
pub struct SwimAnimation {
    pub old: f32,
    pub amount: f32,
    /// `isVisuallySwimming`: in the swimming pose (or still in the gliding pose after a glide ended).
    pub visually: bool,
    pub in_water: bool,
}
impl SwimAnimation {
    /// `LivingEntity.updateSwimAmount`
    pub fn tick(&mut self, visually: bool, in_water: bool) {
        self.old = self.amount;
        self.amount = if visually { (self.amount + 0.09).min(1.0) } else { (self.amount - 0.09).max(0.0) };
        self.visually = visually;
        self.in_water = in_water;
    }
    /// `LivingEntity.getSwimAmount`
    pub fn amount(&self, partial: f32) -> f32 {
        self.old + partial * (self.amount - self.old)
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Goat {
    pub lower_head_tick: i32,
    pub lowering_head: bool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Armadillo {
    pub state: u8,
    pub in_state_ticks: i32,
    pub peek_received: bool,
}

/// `ElytraAnimationState`
#[derive(Clone, Copy, Debug, Default)]
pub struct Elytra {
    pub angles: [f32; 3],
    pub old: [f32; 3],
}

/// `ClientAvatarState`: the cloak behind somebody, and the bob it follows.
#[derive(Clone, Copy, Debug, Default)]
pub struct Cloak {
    pub at: [f64; 3],
    pub old: [f64; 3],
    pub bob: f32,
    pub old_bob: f32,
    pub walk: f32,
    pub old_walk: f32,
}

/// Everything here is by the names Horizon's client has for it. `flag`, `counter`, `ints` and their like mean
/// something else for every species: see [`crate::data`].
#[derive(Clone, Debug, Default)]
pub struct Extra {
    /// Players: crouching and riding (HumanoidModel's poses).
    pub crouching: bool,
    pub passenger: bool,
    /// The vehicle's number, its body before and now if it is alive.
    pub mount: Option<i32>,
    pub vehicle_body: Option<(f32, f32)>,
    pub sprinting: bool,
    /// Below 0 for a baby.
    pub age: i32,
    pub model_scale: f32,
    pub hands: [Held; 2],
    /// What is on its body: a horse's armour, a sulfur cube's block.
    pub body: Held,
    pub charged: bool,
    pub charge_time: i32,
    /// Ticks an item is in use, 0 for not.
    pub using_item: i32,
    pub using_off_hand: bool,
    pub left_handed: bool,
    pub hidden_model_parts: u8,
    pub spectator: bool,
    pub fall_flying: bool,
    pub fall_fly_ticks: i32,
    pub auto_spin_attack: bool,
    pub previous_velocity: DVec3,
    pub swim: SwimAnimation,
    pub elytra: Elytra,
    pub cloak: Cloak,
    pub swing_right_arm: Option<bool>,
    /// A swing that goes on: ticks into it and how long it takes.
    pub swinging: Option<(i32, i32)>,
    pub swing_stab: bool,
    /// Ticks since its spear, held out, met somebody.
    pub met: i32,
    pub pose: u8,
    /// Which way the bed faces it sleeps in, if it does: 1 north, 2 south, 3 west, 4 east.
    pub bed: u8,
    pub color: u8,
    pub sheared: bool,
    pub tame: bool,
    pub chested: bool,
    pub ridden: bool,
    pub leashed: bool,
    pub sitting_pose: bool,
    pub relax_one: bool,
    pub party: bool,
    pub celebrating: bool,
    pub lost_horns: [bool; 2],
    pub size: i32,
    pub flag: bool,
    pub flag2: bool,
    pub counter: i32,
    pub counter2: i32,
    pub anim_ticks: i32,
    pub ints: [i32; 6],
    pub scratch: [i32; 4],
    pub variant: u8,
    pub variant2: u8,
    pub variant3: u8,
    pub carried: Option<i32>,
    pub anger: i32,
    pub egg_time: i32,
    pub goat: Goat,
    pub armadillo: Armadillo,
    pub axolotl: crate::axolotl::Animation,
    pub bee: bee::Bee,
    pub panda: panda::State,
    pub pose_change_tick: i64,
    pub camel_sitting: bool,
    /// Where those it looks at are: a guardian's or a wither's heads' targets.
    pub targets: [Option<[f64; 3]>; 3],
    /// Where its looks go, and in how many ticks.
    pub yaw_to: (f32, i32),
    pub head_to: (f32, i32),
    pub pitch_to: (f32, i32),
    stable_head: f32,
    stable_time: i32,
}

#[derive(Clone, Debug)]
pub struct Mob {
    pub id: i32,
    species: Species,
    pub kind: Anim,
    pub width: f32,
    pub height: f32,
    /// Ticks it has been here.
    pub age: i32,
    pub position: DVec3,
    pub velocity: DVec3,
    pub on_ground: bool,
    pub in_water: bool,
    pub yaw: f32,
    pub previous_yaw: f32,
    pub body_yaw: f32,
    pub previous_body_yaw: f32,
    pub head_yaw: f32,
    pub previous_head_yaw: f32,
    pub head_pitch: f32,
    pub previous_head_pitch: f32,
    pub limb_position: f32,
    pub limb_speed: f32,
    pub previous_limb_speed: f32,
    pub health: f32,
    pub max_health: f32,
    /// Ticks since it died, at most 20.
    pub death_time: i32,
    pub hurt: bool,
    pub no_ai: bool,
    pub aggressive: bool,
    pub jumping: bool,
    pub ticks_frozen: i32,
    /// A creeper's.
    pub swell: i32,
    pub previous_swell: i32,
    pub swell_dir: i32,
    /// Named Dinnerbone or Grumm.
    pub upside_down: bool,
    pub random: Random,
    pub anim: AnimState,
    pub extra: Extra,
}

impl Extra {
    pub fn main_hand_id(&self) -> Held {
        self.hands[0]
    }
    pub fn off_hand_id(&self) -> Held {
        self.hands[1]
    }
    pub fn body_id(&self) -> Held {
        self.body
    }
}

/// What a tick needs to know of the world.
#[derive(Clone, Copy, Debug)]
pub struct Around {
    /// Where the game has it.
    pub position: DVec3,
    pub in_water: bool,
    pub rain: bool,
    pub game_time: i64,
    /// Its vehicle's body before and now, if it sits on something alive.
    pub vehicle: Option<(f32, f32)>,
    /// The player's own yaw, head's yaw and pitch, which are exact.
    pub own: Option<[f32; 3]>,
    pub nether: bool,
    pub thunder: bool,
}

impl Mob {
    /// Of an entity type by its name without a namespace; nothing if it isn't alive.
    pub fn new(id: i32, name: &str, size: [f32; 2], position: [f64; 3], yaw: f32, head_yaw: f32, pitch: f32) -> Option<Mob> {
        let name = if name == "player" { "mannequin" } else { name };
        let (_, species, kind) = *species::ALL.iter().find(|s| s.0 == name)?;
        let position = DVec3::from_array(position);
        let mut m = Mob {
            id,
            species,
            kind,
            width: size[0],
            height: size[1],
            age: 0,
            position,
            velocity: DVec3::ZERO,
            on_ground: false,
            in_water: false,
            yaw,
            previous_yaw: yaw,
            body_yaw: head_yaw,
            previous_body_yaw: head_yaw,
            head_yaw,
            previous_head_yaw: head_yaw,
            head_pitch: pitch,
            previous_head_pitch: pitch,
            limb_position: 0.0,
            limb_speed: 0.0,
            previous_limb_speed: 0.0,
            health: 1.0,
            max_health: 20.0,
            death_time: 0,
            hurt: false,
            no_ai: false,
            aggressive: false,
            jumping: false,
            ticks_frozen: 0,
            swell: 0,
            previous_swell: 0,
            swell_dir: -1,
            upside_down: false,
            random: Random::new(id),
            anim: AnimState::default(),
            extra: Extra { charge_time: 25, ..Extra::default() },
        };
        // What the server only sends once it changed.
        match species {
            Species::SnowGolem => m.extra.sheared = false,
            Species::Wolf | Species::Cat => m.extra.color = 14,
            Species::Slime | Species::MagmaCube | Species::SulfurCube => m.extra.size = 1,
            Species::Shulker => m.extra.color = 16,
            Species::Salmon => m.extra.variant = 1,
            Species::Creaking => m.extra.flag2 = false,
            Species::IronGolem => m.max_health = 100.0,
            Species::Wither => m.max_health = 300.0,
            _ => {}
        }
        m.extra.cloak.at = position.to_array();
        m.extra.cloak.old = position.to_array();
        Some(m)
    }

    pub fn species(&self) -> Species {
        self.species
    }
    /// A player, or what looks like one.
    pub fn avatar(&self) -> bool {
        self.species == Species::Mannequin
    }
    pub fn is_baby(&self) -> bool {
        self.extra.age < 0
    }
    pub fn alive(&self) -> bool {
        self.death_time == 0 && self.health > 0.0
    }
    pub fn main_arm_left(&self) -> bool {
        self.extra.left_handed
    }
    pub fn model_scale(&self) -> f32 {
        let scale = if self.extra.model_scale > 0.0 { self.extra.model_scale } else { 1.0 };
        if self.species == Species::HappyGhast { scale.min(1.0) } else { scale }
    }
    /// `Entity.getEyeY`, as far as anything here asks.
    pub fn eye_y(&self) -> f64 {
        self.position.y + f64::from(self.height() * 0.5)
    }
    pub fn is_fully_frozen(&self) -> bool {
        self.ticks_frozen >= 140
    }
    pub fn height(&self) -> f32 {
        self.height * self.model_scale() * if self.is_baby() { 0.5 } else { 1.0 }
    }

    /// `LivingEntity.swing`: with which hand, for how many ticks, and whether it is a stab.
    pub fn swing(&mut self, off_hand: bool) {
        let item = self.extra.hands[usize::from(off_hand)];
        let spear = item.and_then(spear::Kinetic::of);
        self.swing_for(off_hand, spear.is_some(), spear.map_or(6, |k| k.attack_ticks));
    }

    pub fn swing_for(&mut self, off_hand: bool, stab: bool, takes: i32) {
        if self.extra.swinging.is_none_or(|(t, all)| t >= all / 2 || t < 0) {
            self.extra.swinging = Some((-1, takes));
            self.extra.swing_stab = stab;
            self.extra.swing_right_arm = Some(off_hand == self.main_arm_left());
        }
    }

    /// Begins or ends using an item.
    pub fn use_item(&mut self, using: bool, off_hand: bool) {
        self.extra.using_off_hand = off_hand;
        if !using {
            self.extra.using_item = 0;
        } else if self.extra.using_item == 0 {
            self.extra.using_item = 1;
        }
    }

    /// Where the server has it look now: reached in three ticks.
    pub fn look(&mut self, yaw: f32, pitch: f32) {
        self.extra.yaw_to = (yaw, 3);
        self.extra.pitch_to = (pitch, 3);
    }
    pub fn look_head(&mut self, yaw: f32) {
        self.extra.head_to = (yaw, 3);
    }

    /// A game tick of a client: `LivingEntity.tick` and what its kind does then.
    pub fn tick(&mut self, a: &Around, events: &mut Vec<MobEvent>) {
        self.age += 1;
        (self.previous_yaw, self.previous_body_yaw, self.previous_head_yaw, self.previous_head_pitch) = (self.yaw, self.body_yaw, self.head_yaw, self.head_pitch);
        self.in_water = a.in_water;
        let moved = a.position - self.position;
        self.extra.previous_velocity = self.velocity;
        self.velocity = moved;
        self.position = a.position;
        if self.health <= 0.0 {
            self.death_time = (self.death_time + 1).min(20);
        }
        // LivingEntity.updateSwingTime
        self.extra.met += 1;
        self.anim.attack_anim_o = self.anim.attack_anim;
        if let Some((t, all)) = self.extra.swinging {
            self.extra.swinging = (t + 1 < all).then_some((t + 1, all));
            if t + 1 >= all {
                (self.extra.swing_right_arm, self.extra.swing_stab) = (None, false);
            }
        }
        self.anim.attack_anim = self.extra.swinging.map_or(0.0, |(t, all)| t as f32 / all as f32);
        if let Some([yaw, head, pitch]) = a.own {
            (self.yaw, self.head_yaw, self.head_pitch) = (yaw, head, pitch);
        } else {
            // SteppedInterpolationHandler and LivingEntity.lerpHeadRotationStep
            let step = |at: &mut f32, to: &mut (f32, i32), round: bool| {
                if to.1 > 0 {
                    *at += if round { wrap(to.0 - *at) } else { to.0 - *at } / to.1 as f32;
                    to.1 -= 1;
                }
            };
            step(&mut self.yaw, &mut self.extra.yaw_to, true);
            step(&mut self.head_yaw, &mut self.extra.head_to, true);
            step(&mut self.head_pitch, &mut self.extra.pitch_to, false);
        }
        self.extra.vehicle_body = a.vehicle;
        if self.extra.using_item > 0 {
            self.extra.using_item += 1;
        }
        if self.avatar() {
            self.turn_like_a_player(moved);
            self.tick_avatar();
        } else if self.alive() {
            self.turn_body(moved);
        }
        // LivingEntity.updateWalkAnimation
        self.previous_limb_speed = self.limb_speed;
        if self.alive() {
            let up = if matches!(self.species, Species::Bee | Species::Parrot) { moved.y } else { 0.0 };
            let far = (moved.x * moved.x + up * up + moved.z * moved.z).sqrt() as f32;
            let (target, factor) = match self.species {
                Species::Creaking => ((far * 25.0).min(3.0), 0.4),
                Species::Frog => (if self.anim.states[0].started.is_some() { 0.0 } else { (far * 25.0).min(1.0) }, 0.4),
                Species::Camel | Species::CamelHusk => (if camel::sitting(self) || self.anim.states[4].started.is_some() { 0.0 } else { (far * 6.0).min(1.0) }, 0.2),
                _ => ((far * 4.0).min(1.0), 0.4),
            };
            self.limb_speed += (target - self.limb_speed) * factor;
            self.limb_position += self.limb_speed;
        } else {
            self.limb_speed = 0.0;
        }
        self.tick_kind(a, events);
    }

    /// `BodyRotationControl.clientTick`
    fn turn_body(&mut self, moved: DVec3) {
        // A shulker's body stays, only its head turns.
        if self.species == Species::Shulker {
            (self.body_yaw, self.previous_body_yaw) = (0.0, 0.0);
            return;
        }
        let most = match self.species {
            Species::Dolphin | Species::Axolotl => 1.0,
            Species::Frog => 5.0,
            Species::Breeze | Species::Camel | Species::CamelHusk => 30.0,
            Species::Sniffer => 50.0,
            Species::Goat => 15.0,
            Species::Armadillo => 32.0,
            Species::Ravager => 45.0,
            _ => 75.0,
        };
        let near = |from: f32, to: f32, most: f32| to - wrap(to - from).clamp(-most, most);
        let e = &mut self.extra;
        if moved.x * moved.x + moved.z * moved.z > 2.5e-7 {
            self.body_yaw = self.yaw;
            self.head_yaw = near(self.head_yaw, self.body_yaw, most);
            (e.stable_head, e.stable_time) = (self.head_yaw, 0);
        } else if (self.head_yaw - e.stable_head).abs() > 15.0 {
            (e.stable_head, e.stable_time) = (self.head_yaw, 0);
            self.body_yaw = near(self.body_yaw, self.head_yaw, most);
        } else {
            e.stable_time += 1;
            if e.stable_time > 10 {
                let t = ((e.stable_time - 10) as f32 / 10.0).clamp(0.0, 1.0);
                self.body_yaw = near(self.body_yaw, self.head_yaw, most * (1.0 - t));
            }
        }
    }

    /// `LivingEntity.tickHeadTurn` for players: the body follows the walk and the look.
    fn turn_like_a_player(&mut self, moved: DVec3) {
        let mut goal = self.body_yaw;
        if moved.x * moved.x + moved.z * moved.z > 0.0025 {
            let way = (moved.z.atan2(moved.x) as f32).to_degrees() - 90.0;
            let off = (wrap(self.yaw) - way).abs();
            goal = if off > 95.0 && off < 265.0 { way - 180.0 } else { way };
        }
        if self.anim.attack_anim > 0.0 {
            goal = self.yaw;
        }
        self.body_yaw += wrap(goal - self.body_yaw) * 0.3;
        let off = wrap(self.yaw - self.body_yaw);
        if off.abs() > 50.0 {
            self.body_yaw += off - off.signum() * 50.0;
        }
    }

    /// `AbstractClientPlayer.tick` and what `LivingEntity` does for gliding and swimming.
    fn tick_avatar(&mut self) {
        let e = &mut self.extra;
        e.fall_flying = e.pose == sync::FALL_FLYING;
        e.crouching = e.pose == sync::CROUCHING;
        e.fall_fly_ticks = if e.fall_flying { e.fall_fly_ticks + 1 } else { 0 };
        e.auto_spin_attack = e.pose == sync::SPIN_ATTACK;
        e.swim.tick(e.pose == sync::SWIMMING, self.in_water);
        // ElytraAnimationState.tick
        e.elytra.old = e.elytra.angles;
        use std::f32::consts::PI;
        let goal = if e.fall_flying {
            let (v, long) = (self.velocity, self.velocity.length());
            let dive = if v.y < 0.0 && long > 0.0 { 1.0 - (-v.y / long).powf(1.5) as f32 } else { 1.0 };
            [PI / 12.0 + (PI / 9.0 - PI / 12.0) * dive, 0.0, -PI / 12.0 + (PI / 12.0 - PI / 2.0) * dive]
        } else if e.crouching {
            [PI * 2.0 / 9.0, 0.087_266_46, -PI / 4.0]
        } else {
            [PI / 12.0, 0.0, -PI / 12.0]
        };
        for (a, b) in e.elytra.angles.iter_mut().zip(goal) {
            *a += (b - *a) * 0.3;
        }
        // ClientAvatarState.moveCloak
        let c = &mut e.cloak;
        c.old = c.at;
        let at = self.position.to_array();
        for i in 0..3 {
            let d = at[i] - c.at[i];
            if d.abs() > 10.0 {
                (c.at[i], c.old[i]) = (at[i], at[i]);
            } else {
                c.at[i] += d * 0.25;
            }
        }
        c.old_walk = c.walk;
        let far = self.velocity.x.hypot(self.velocity.z) as f32;
        c.walk += far * 0.6;
        c.old_bob = c.bob;
        let goal = if e.passenger || !self.on_ground || self.health <= 0.0 || e.swim.visually { 0.0 } else { far.min(0.1) };
        c.bob += (goal - c.bob) * 0.4;
    }

    fn tick_kind(&mut self, a: &Around, events: &mut Vec<MobEvent>) {
        match self.species {
            Species::Creeper => {
                self.previous_swell = self.swell;
                self.swell = (self.swell + self.swell_dir).clamp(0, 30);
            }
            Species::Chicken => farm::chicken_flap(self),
            Species::Parrot => parrot::flap(self),
            Species::Bee => bee::client_tick(self),
            Species::Fox => fox::client_tick(self),
            Species::Panda => panda::client_tick(self, a.thunder),
            Species::PolarBear => polar_bear::client_tick(self),
            Species::Bat => bat::setup_animation_states(self),
            Species::Rabbit => {
                rabbit::base_tick(self);
                rabbit::post_tick(self);
            }
            Species::Slime | Species::MagmaCube | Species::SulfurCube => cube::client_tick(self, events),
            Species::Squid | Species::GlowSquid => aquatic::squid_client_step(self, events),
            Species::Wither => wither::client_tick(self),
            Species::Wolf => tame::client_tick(self, a.rain, events),
            Species::Cat => {
                self.anim.vo = self.anim.v;
                tame::cat_amounts(self);
            }
            Species::Hoglin | Species::Piglin | Species::PiglinBrute => piglin::client_converting(self, a.nether),
            Species::Villager | Species::WanderingTrader if self.extra.ints[0] > 0 => self.extra.ints[0] -= 1,
            Species::Guardian | Species::ElderGuardian => guardian::client_tick(self),
            _ => {}
        }
        sync::client_tick(self, a.game_time, events);
    }
}
