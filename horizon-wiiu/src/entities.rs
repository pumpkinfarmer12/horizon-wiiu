//! The entities around the player: where the server says they are, how they walk, and drawing them
//! with their models. The vertices are worked out here every frame, in world space with the light
//! where the entity is, so each kind of image is one draw.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use horizon_protocol::item::{Component, component};
use horizon_protocol::entity_data::Value;
use horizon_protocol::packets::play;

use crate::draw::{Draw, Img, Mode, Phase, Vertex};
use crate::math::{Frustum, Mat4, Place};
use crate::pack::{EntityPart, EntityType, Interface, Item, Kind, Layer, Models, Moves, Odd, Pick, Stands};
use crate::skins::Skin;
use crate::text::{Words, rich};
use crate::sky::Air;
use crate::things::{self, Moving, Where};
use crate::world::{Grid, World};

/// An entity the server told us about. It moves from where it was drawn to where the server says
/// over three ticks, as in Minecraft.
#[derive(Clone, Debug)]
pub struct Entity {
    pub kind: i32,
    pub uuid: u128,
    from: [f64; 3],
    to: [f64; 3],
    moved: Instant,
    /// Degrees: the way it faces, its head's way, and up or down.
    yaw: f32,
    head_yaw: f32,
    pitch: f32,
    invisible: bool,
    sneaking: bool,
    baby: bool,
    /// A size, a worth, a block: the one number some things are about.
    number: i32,
    /// Its variant, second and third numbers and colour (see [`EntityType::slots`]).
    look: [i32; 4],
    tame: bool,
    sheared: bool,
    skin: Option<Skin>,
    /// A name of its own, and whether it always shows.
    name: Option<String>,
    name_shows: bool,
    /// What it rides.
    rides: Option<i32>,
    /// The player steers it: it is where the player says.
    steered: bool,
    /// What only some kinds have.
    more: Option<Box<More>>,
    /// What AddEntity said about it: a falling block's state, for one.
    data: i32,
    /// Held right and left, then worn on the feet, legs, chest, head and body, and a saddle.
    worn: [Option<i32>; 8],
    burning: bool,
    /// Ticks in powder snow; 140 is frozen through.
    frozen: i32,
    /// Pose: 0 standing, 1 gliding, 2 sleeping, 3 swimming, 4 spinning, 5 crouching; and the bed.
    pose: i32,
    bed: Option<[i32; 3]>,
    /// Ticks since it died.
    dead: Option<f32>,
    /// Ticks into a blow, and how long it is.
    blow: Option<f32>,
    on_ground: bool,
    /// The item it is, if it lies on the ground.
    item: Option<i32>,
    /// A rocket's bursts.
    /// The map it shows.
    map: Option<i32>,
    bangs: Vec<horizon_protocol::item::FireworkExplosion>,
    hurt: Option<Instant>,
    born: Instant,
    /// The body's way follows the walk and the head; how far the legs are and how much they swing.
    body: f32,
    walk: f32,
    swing: f32,
    last: [f64; 3],
}

/// Displays, armour stands, frames and paintings.
#[derive(Clone, Debug)]
pub struct More {
    /// An armour stand's: small 1, arms 4, no base 8, marker 16; or a text's.
    flags: u8,
    /// An armour stand's head, body, left arm, right arm, left leg and right leg, in degrees.
    parts: [[f32; 3]; 6],
    /// Where a frame or painting hangs, and how its item is turned.
    side: i32,
    turn: i32,
    /// A display's: how long a change takes, when it began, and from where to where.
    takes: i32,
    since: Instant,
    from: Shown,
    to: Shown,
    billboard: i8,
    bright: i32,
    reach: f32,
    text: String,
    wide: i32,
    back: i32,
    opacity: i8,
}

/// Display's move, turn, stretch, turn.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Shown {
    moved: [f32; 3],
    left: [f32; 4],
    scale: [f32; 3],
    right: [f32; 4],
}

const PLAINLY: Shown = Shown { moved: [0.0; 3], left: [0.0, 0.0, 0.0, 1.0], scale: [1.0; 3], right: [0.0, 0.0, 0.0, 1.0] };

impl Shown {
    fn between(&self, o: &Shown, t: f32) -> Shown {
        fn mix<const N: usize>(a: [f32; N], b: [f32; N], t: f32) -> [f32; N] {
            std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
        }
        // Turns the short way round.
        let turn = |a: [f32; 4], b: [f32; 4]| {
            let near = (0..4).map(|i| a[i] * b[i]).sum::<f32>();
            let q = mix(a, if near < 0.0 { b.map(|v| -v) } else { b }, t);
            let long = q.iter().map(|v| v * v).sum::<f32>().sqrt().max(1.0e-6);
            q.map(|v| v / long)
        };
        Shown { moved: mix(self.moved, o.moved, t), left: turn(self.left, o.left), scale: mix(self.scale, o.scale, t), right: turn(self.right, o.right) }
    }

    fn place(&self) -> Place {
        let [x, y, z] = self.moved;
        let [a, b, c] = self.scale;
        Place::all(&[Place::moved(x, y, z), Place::quat(self.left), Place::scaled(a, b, c), Place::quat(self.right)])
    }
}

impl Default for More {
    fn default() -> More {
        // ArmorStand's own pose.
        let parts = [[0.0; 3], [0.0; 3], [-10.0, 0.0, -10.0], [-15.0, 0.0, 10.0], [-1.0, 0.0, -1.0], [1.0, 0.0, 1.0]];
        More {
            flags: 0,
            parts,
            side: 3,
            turn: 0,
            takes: 0,
            since: Instant::now(),
            from: PLAINLY,
            to: PLAINLY,
            billboard: 0,
            bright: -1,
            reach: 1.0,
            text: String::new(),
            wide: 200,
            back: 0x4000_0000,
            opacity: -1,
        }
    }
}

/// How long a move takes: three ticks.
const MOVE_TIME: f64 = 0.15;

impl Entity {
    fn new(p: &play::AddEntity, ty: Option<&EntityType>) -> Entity {
        let (now, turn) = (Instant::now(), |v: i8| f32::from(v) * 360.0 / 256.0);
        let name = ty.map_or("", |t| t.name.as_str());
        let has_more = name.ends_with("_display") || matches!(name, "armor_stand" | "painting" | "item_frame" | "glow_item_frame");
        let start = ty.map_or([0; 4], |t| t.start);
        let thrown = ty.is_some_and(|t| t.stands == Stands::Thrown);
        Entity {
            map: None,
            bangs: Vec::new(),
            kind: p.kind,
            uuid: p.uuid,
            from: p.position,
            to: p.position,
            moved: now,
            yaw: turn(p.yaw),
            head_yaw: turn(p.head_yaw),
            pitch: turn(p.pitch),
            invisible: false,
            sneaking: false,
            baby: false,
            number: 0,
            look: start.map(i32::from),
            tame: false,
            sheared: false,
            skin: None,
            name: None,
            name_shows: false,
            rides: None,
            steered: false,
            more: has_more.then(|| Box::new(More { side: p.data, ..More::default() })),
            data: p.data,
            worn: [None; 8],
            burning: false,
            frozen: 0,
            pose: 0,
            bed: None,
            dead: None,
            blow: None,
            on_ground: false,
            item: thrown.then(|| i32::from(u16::from_be_bytes([start[0], start[1]]))),
            hurt: None,
            born: now,
            body: turn(p.yaw),
            walk: 0.0,
            swing: 0.0,
            last: p.position,
        }
    }

    /// Data about how it looks, by what the pack says its slot is.
    fn say(&mut self, what: u8, value: &Value, orders: &HashMap<String, Vec<u8>>, registries: &[crate::pack::Registry]) {
        match (what, value) {
            (1, Value::Byte(v)) => self.look[0] = i32::from(*v as u8),
            (1, Value::Int(v) | Value::Id(v)) => self.look[0] = *v,
            (3, Value::Int(v) | Value::Id(v)) => self.look[3] = *v & 15,
            (4, Value::Byte(flags)) => self.tame = flags & 4 != 0,
            (5, Value::Byte(v)) => (self.look[3], self.sheared) = (i32::from(v & 15), v & 16 != 0),
            (6, Value::Int(v)) => (self.look[0], self.look[1]) = (v & 255, v >> 8 & 255),
            // Type, job and level.
            (7, Value::Ids(v)) if v.len() == 3 => (self.look[0], self.look[1], self.look[2]) = (v[0], v[1], v[2].clamp(1, 5) - 1),
            // TropicalFish: size, pattern, its colour and the pattern's.
            (8, Value::Int(v)) => self.look = [(v & 1) * 6 + (v >> 8 & 255).min(5), v >> 16 & 15, v >> 24 & 15, 0],
            (9, Value::Int(v)) => self.number = *v,
            (11, Value::Byte(v)) => self.look[1] = i32::from(*v),
            (12, Value::Bool(v)) => self.sheared = *v,
            (0x20.., Value::Id(v)) => {
                // Numbers in the server's order; a holder's are one more.
                let order = registries.get(usize::from(what - 0x20)).and_then(|r| orders.get(&r.name));
                self.look[0] = order.and_then(|o| o.get(*v as usize)).map_or(0, |v| i32::from(*v));
            }
            _ => {}
        }
    }

    /// Displays, armour stands, frames, paintings.
    fn say_more(&mut self, name: &str, slot: u8, value: &Value, words: &Words) {
        let Some(m) = &mut self.more else { return };
        if name.ends_with("_display") {
            let change = |m: &mut More, f: &dyn Fn(&mut Shown)| {
                let mut to = m.to;
                f(&mut to);
                if to != m.to {
                    if m.since.elapsed().as_millis() > 0 {
                        (m.from, m.since) = (m.now(), Instant::now());
                    }
                    m.to = to;
                }
            };
            match (slot, value) {
                (9, Value::Int(v)) => m.takes = *v,
                (11, Value::Floats(v)) if v.len() == 3 => change(m, &|s| s.moved = [v[0], v[1], v[2]]),
                (12, Value::Floats(v)) if v.len() == 3 => change(m, &|s| s.scale = [v[0], v[1], v[2]]),
                (13, Value::Floats(v)) if v.len() == 4 => change(m, &|s| s.left = [v[0], v[1], v[2], v[3]]),
                (14, Value::Floats(v)) if v.len() == 4 => change(m, &|s| s.right = [v[0], v[1], v[2], v[3]]),
                (15, Value::Byte(v)) => m.billboard = *v,
                (16, Value::Int(v)) => m.bright = *v,
                (17, Value::Float(v)) => m.reach = *v,
                (23, Value::Text(t)) => m.text = rich(t, words),
                (23, Value::Id(v)) => self.number = *v,
                (23, Value::Item(stack)) => self.item = stack.as_ref().map(marked),
                (24, Value::Int(v)) => m.wide = *v,
                (24, Value::Byte(v)) => m.turn = i32::from(*v),
                (25, Value::Int(v)) => m.back = *v,
                (26, Value::Byte(v)) => m.opacity = *v,
                (27, Value::Byte(v)) => m.flags = *v as u8,
                _ => {}
            }
            return;
        }
        match (name, slot, value) {
            ("armor_stand", 15, Value::Byte(v)) => m.flags = *v as u8,
            ("armor_stand", 16..=21, Value::Floats(v)) if v.len() == 3 => m.parts[usize::from(slot - 16)] = [v[0], v[1], v[2]],
            ("armor_stand", ..) => {}
            (_, 8, Value::Id(v)) => m.side = *v,
            ("painting", 9, Value::Id(v)) => self.number = *v - 1,
            (_, 9, Value::Item(stack)) => (self.item, self.map) = (stack.as_ref().map(marked), stack.as_ref().and_then(map_of)),
            (_, 10, Value::Int(v)) => m.turn = *v & 7,
            _ => {}
        }
    }

    /// Where it is drawn now.
    pub fn at(&self) -> [f64; 3] {
        let takes = if self.steered { 0.05 } else { MOVE_TIME };
        let t = (self.moved.elapsed().as_secs_f64() / takes).min(1.0);
        std::array::from_fn(|i| self.from[i] + (self.to[i] - self.from[i]) * t)
    }

    fn go(&mut self, to: [f64; 3]) {
        self.from = self.at();
        self.to = to;
        self.moved = Instant::now();
    }

    /// The player steers it here.
    pub fn steer(&mut self, from: [f64; 3], to: [f64; 3], yaw: f32) {
        (self.steered, self.from, self.to, self.moved) = (true, from, to, Instant::now());
        (self.yaw, self.head_yaw) = (yaw, yaw);
    }

    pub fn saddled(&self) -> bool {
        self.worn[7].is_some()
    }

    /// Where it is and which way it looks.
    pub fn stands(&self) -> ([f64; 3], f32) {
        (self.to, self.yaw)
    }

    pub fn let_go(&mut self) {
        self.steered = false;
    }

    /// A game tick: WalkAnimationState, and LivingEntity.tickHeadTurn for the body.
    fn tick(&mut self) {
        let at = self.at();
        let (dx, dz) = ((at[0] - self.last[0]) as f32, (at[2] - self.last[2]) as f32);
        self.last = at;
        let far = (dx * dx + dz * dz).sqrt();
        self.swing += ((far * 4.0).min(1.0) - self.swing) * 0.4;
        self.walk += self.swing;
        let wrap = |d: f32| (d + 180.0).rem_euclid(360.0) - 180.0;
        let goal = if far > 0.05 { dz.atan2(dx).to_degrees() - 90.0 } else { self.body };
        self.body += wrap(goal - self.body) * 0.3;
        // The head turns the body along once it is far round.
        self.dead = self.dead.map(|t| (t + 1.0).min(20.0));
        self.blow = self.blow.map(|t| t + 1.0).filter(|t| *t <= 6.0);
        let off = wrap(self.head_yaw - self.body);
        self.body = self.head_yaw - off.clamp(-50.0, 50.0);
    }
}

impl More {
    /// A display's change so far.
    fn now(&self) -> Shown {
        let t = if self.takes <= 0 { 1.0 } else { (self.since.elapsed().as_secs_f32() * 20.0 / self.takes as f32).min(1.0) };
        self.from.between(&self.to, t)
    }
}

/// Something picked up: for three ticks it flies to who did.
pub struct Taken {
    entity: Entity,
    by: i32,
    at: Instant,
    pub orb: bool,
    /// The sound of it was made.
    pub heard: bool,
}

impl Taken {
    pub fn place(&self) -> [f64; 3] {
        self.entity.at()
    }
}

/// Something the server says happened to an entity, as that was then: it may be gone by the time
/// anybody looks.
pub struct Happened {
    pub id: i32,
    /// Entity.handleEntityEvent's number, or one of those here.
    pub event: i8,
    pub kind: i32,
    pub at: [f64; 3],
    /// Wide and tall.
    pub size: [f32; 2],
    pub item: Option<i32>,
    pub worn: [Option<i32>; 8],
    /// A rocket's bursts, and how it flew.
    pub bangs: Vec<horizon_protocol::item::FireworkExplosion>,
    pub flies: [f64; 3],
}

impl Happened {
    pub const CRIT: i8 = -2;
    pub const MAGIC_CRIT: i8 = -3;
}

#[derive(Default)]
pub struct Around {
    pub map: HashMap<i32, Entity>,
    pub happened: Vec<Happened>,
    pub taken: Vec<Taken>,
    /// Players' names and skins by their UUIDs.
    pub names: HashMap<u128, (String, Skin)>,
    /// What the pack knows of them.
    pub types: Arc<Vec<EntityType>>,
    pub registries: Arc<Vec<crate::pack::Registry>>,
    pub words: Arc<Words>,
    /// The server's order of those registries: our number by its own.
    pub orders: HashMap<String, Vec<u8>>,
    /// Paintings' names in the server's order.
    pub paintings: Vec<String>,
}

impl Around {
    /// The world is gone; what is known stays.
    pub fn clear(&mut self) {
        self.map.clear();
        self.happened.clear();
    }

    /// Something happened to one of them.
    fn happens(&mut self, id: i32, event: i8) {
        let Some(e) = self.map.get(&id) else { return };
        let size = self.types.get(e.kind as usize).map_or([0.6, 1.8], |t| [t.width, t.height]);
        let takes = e.moved.elapsed().as_secs_f64().max(0.05);
        self.happened.push(Happened {
            id,
            event,
            kind: e.kind,
            at: e.at(),
            size,
            item: e.item.map(|i| i & !things::GLINT),
            worn: e.worn,
            bangs: e.bangs.clone(),
            flies: std::array::from_fn(|i| (e.to[i] - e.from[i]) / (takes / 0.05).max(1.0)),
        });
        // Nobody looks while the console is the system's.
        if self.happened.len() > 500 {
            self.happened.clear();
        }
    }

    /// The player's own, for seeing it from outside: where it was and is, yaw and pitch, what it has on.
    #[allow(clippy::too_many_arguments)]
    pub fn own(&mut self, id: i32, kind: i32, uuid: u128, from: [f64; 3], to: [f64; 3], look: [f32; 2], sneaking: bool, pose: i32, bed: Option<[i32; 3]>, worn: [Option<i32>; 8]) {
        let types = &self.types;
        let e = self.map.entry(id).or_insert_with(|| {
            let p = play::AddEntity { id, uuid, kind, position: to, velocity: [0.0; 3], pitch: 0, yaw: 0, head_yaw: 0, data: 0 };
            Entity::new(&p, types.get(kind as usize))
        });
        e.steer(from, to, look[0]);
        (e.pitch, e.sneaking, e.pose, e.bed, e.worn) = (look[1], sneaking, pose, bed, worn);
    }

    /// Whether it burns, and how frozen it is, out of 1.
    pub fn suffers(&self, id: i32) -> (bool, f32) {
        self.map.get(&id).map_or((false, 0.0), |e| (e.burning, (e.frozen as f32 / 140.0).clamp(0.0, 1.0)))
    }

    /// Its arm swings.
    pub fn struck(&mut self, id: i32) {
        if let Some(e) = self.map.get_mut(&id) {
            e.blow = Some(0.0);
        }
    }

    /// Whether a rocket is pushing somebody.
    pub fn rocket_on(&self, id: i32) -> bool {
        self.map.values().any(|e| e.number == id + 1 && self.types.get(e.kind as usize).is_some_and(|t| t.name == "firework_rocket"))
    }

    /// Whether somebody's line is out.
    pub fn bobber_of(&self, id: i32) -> bool {
        self.map.values().any(|e| e.data == id && self.types.get(e.kind as usize).is_some_and(|t| t.name == "fishing_bobber"))
    }

    /// The skin of somebody in the list of players.
    pub fn skin(&self, uuid: u128) -> Option<Skin> {
        self.names.get(&uuid).map(|n| n.1)
    }
}

/// The entities around the player, shared by the network thread and the render loop.
pub type Entities = Arc<Mutex<Around>>;

/// Which map a thing is.
pub fn map_of(s: &horizon_protocol::item::Stack) -> Option<i32> {
    match s.component(component::MAP_ID) {
        Some(Component::Int(id)) => Some(*id),
        _ => None,
    }
}

/// An item's number, marked if it is enchanted.
fn marked(s: &horizon_protocol::item::Stack) -> i32 {
    s.item | if crate::screen::seen(s).glint { things::GLINT } else { 0 }
}

/// What the entity packets say.
pub fn track(entities: &Entities, packet: play::Clientbound) {
    let Ok(mut around) = entities.lock() else { return };
    match &packet {
        play::Clientbound::EntityEvent(p) => around.happens(p.id, p.event),
        play::Clientbound::Animate(p) if p.action == 4 => around.happens(p.id, Happened::CRIT),
        play::Clientbound::Animate(p) if p.action == 5 => around.happens(p.id, Happened::MAGIC_CRIT),
        _ => {}
    }
    let Around { map, names, types, registries, words, orders, taken, .. } = &mut *around;
    let turn = |v: i8| f32::from(v) * 360.0 / 256.0;
    match packet {
        play::Clientbound::AddEntity(p) => {
            map.insert(p.id, Entity::new(&p, types.get(p.kind as usize)));
        }
        play::Clientbound::MoveEntityPos(play::MoveEntityPos(m))
        | play::Clientbound::MoveEntityPosRot(play::MoveEntityPosRot(m))
        | play::Clientbound::MoveEntityRot(play::MoveEntityRot(m)) => {
            if let Some(e) = map.get_mut(&m.id) {
                if let Some(delta) = &m.delta {
                    e.go(delta.end(e.to));
                }
                e.on_ground = m.on_ground;
                if let Some((yaw, pitch)) = m.rotation {
                    (e.yaw, e.pitch) = (turn(yaw), turn(pitch));
                }
            }
        }
        play::Clientbound::RotateHead(p) => {
            if let Some(e) = map.get_mut(&p.id) {
                e.head_yaw = turn(p.head_yaw);
            }
        }
        play::Clientbound::EntityPositionSync(p) => {
            if let Some(e) = map.get_mut(&p.id) {
                e.go(p.path.end());
            }
        }
        play::Clientbound::TeleportEntity(p) => {
            if let Some(e) = map.get_mut(&p.id) {
                let was = [e.to[0], e.to[1], e.to[2]];
                e.go(std::array::from_fn(|i| p.position[i] + if p.relatives & 1 << i != 0 { was[i] } else { 0.0 }));
                e.yaw = p.yaw + if p.relatives & 8 != 0 { e.yaw } else { 0.0 };
                e.pitch = p.pitch + if p.relatives & 16 != 0 { e.pitch } else { 0.0 };
                e.on_ground = p.on_ground;
            }
        }
        // It flies to who takes it.
        play::Clientbound::TakeItemEntity(p) => {
            if let Some(e) = map.get(&p.item) {
                let orb = types.get(e.kind as usize).is_some_and(|t| t.name == "experience_orb");
                taken.push(Taken { entity: e.clone(), by: p.player, at: Instant::now(), orb, heard: false });
            }
        }
        play::Clientbound::DamageEvent(p) => {
            if let Some(e) = map.get_mut(&p.id) {
                e.hurt = Some(Instant::now());
            }
        }
        play::Clientbound::SetEntityData(p) => {
            let Some(e) = map.get_mut(&p.id) else { return };
            let Some(ty) = types.get(e.kind as usize) else { return };
            for (slot, _, value) in p.values {
                if let Some((_, what)) = ty.slots.iter().find(|s| s.0 == slot) {
                    e.say(*what, &value, orders, registries);
                    continue;
                }
                match (slot, value) {
                    (0, Value::Byte(flags)) => (e.burning, e.invisible, e.sneaking) = (flags & 1 != 0, flags & 0x20 != 0, flags & 2 != 0),
                    (2, Value::OptText(name)) => e.name = name.map(|n| rich(&n, words)),
                    (3, Value::Bool(shows)) => e.name_shows = shows,
                    (6, Value::Id(pose)) => e.pose = pose,
                    (7, Value::Int(ticks)) => e.frozen = ticks,
                    (14, Value::OptPos(bed)) if ty.category != 0 => e.bed = bed,
                    (slot @ 8.., value) if e.more.is_some() => {
                        if let (9, Value::Float(health)) = (slot, &value) {
                            e.dead = (*health <= 0.0).then_some(0.0);
                        } else {
                            e.say_more(&ty.name, slot, &value, words);
                        }
                    }
                    // A living thing's health.
                    (9, Value::Float(health)) => {
                        if health > 0.0 {
                            e.dead = None;
                        } else if e.dead.is_none() {
                            e.dead = Some(0.0);
                        }
                    }
                    (8, Value::Item(stack)) => {
                        if let Some(Component::Fireworks { explosions, .. }) = stack.as_ref().and_then(|s| s.component(component::FIREWORKS)) {
                            e.bangs.clone_from(explosions);
                        }
                        e.map = stack.as_ref().and_then(map_of);
                        e.item = stack.map(|s| marked(&s));
                    }
                    // A rocket somebody glides with, one more than their number.
                    (9, Value::Id(v)) if ty.name == "firework_rocket" => e.number = v,
                    (16, Value::Bool(baby)) => e.baby = baby,
                    (17, Value::Profile(p)) => {
                        let textures = p.properties.iter().find(|p| p.name == "textures").map(|p| p.value.as_str());
                        e.skin = Some(Skin::of(p.uuid.unwrap_or(0), textures));
                    }
                    (8 | 18, Value::Int(v) | Value::Id(v)) if ty.category == 0 => e.number = v,
                    _ => {}
                }
            }
        }
        play::Clientbound::SetPassengers(p) => {
            for e in map.values_mut().filter(|e| e.rides == Some(p.vehicle)) {
                // It gets off where it sat.
                e.rides = None;
            }
            for id in p.passengers {
                if let Some(e) = map.get_mut(&id) {
                    e.rides = Some(p.vehicle);
                }
            }
        }
        play::Clientbound::SetEquipment(p) => {
            if let Some(e) = map.get_mut(&p.id) {
                for (slot, stack) in p.slots {
                    if let Some(w) = e.worn.get_mut(slot as usize) {
                        *w = stack.map(|s| marked(&s));
                    }
                }
            }
        }
        play::Clientbound::Animate(p) => {
            // 0: the main hand strikes.
            if let Some(e) = map.get_mut(&p.id)
                && p.action == 0
            {
                e.blow = Some(0.0);
            }
        }
        play::Clientbound::SwingAnimation(p) => {
            if let Some(e) = map.get_mut(&p.id)
                && p.hand == 0
            {
                e.blow = Some(0.0);
            }
        }
        play::Clientbound::RemoveEntities(p) => {
            for id in p.ids {
                map.remove(&id);
            }
        }
        play::Clientbound::PlayerInfoUpdate(p) => {
            for e in p.entries {
                if let Some(name) = e.name {
                    let textures = e.properties.iter().find(|p| p.name == "textures").map(|p| p.value.as_str());
                    names.insert(e.uuid, (name, Skin::of(e.uuid, textures)));
                }
            }
        }
        _ => {}
    }
}

/// A game tick for all of them.
pub fn tick(entities: &Entities) {
    if let Ok(mut around) = entities.lock() {
        around.map.values_mut().for_each(Entity::tick);
        around.taken.retain(|t| t.at.elapsed().as_millis() < 150);
    }
}

/// How far entities are drawn, in blocks.
const REACH: f64 = 64.0;

/// Sheep.createSheepColor: the dyes, three quarters as bright; white wool a little grey.
const WOOL: [[u8; 3]; 16] = [
    [231, 236, 236], [186, 96, 21], [149, 58, 141], [43, 134, 163], [190, 162, 45], [96, 149, 23], [182, 104, 127], [53, 59, 61],
    [117, 117, 113], [16, 117, 117], [102, 37, 138], [45, 51, 127], [98, 63, 37], [70, 93, 16], [132, 34, 28], [21, 21, 24],
];

/// What drawing entities needs besides them.
pub struct Scene<'a> {
    pub world: &'a World,
    pub blocks: &'a crate::pack::Blocks,
    pub models: &'a Models,
    pub items: &'a [Item],
    pub atlas: &'a Interface,
    pub moving: &'a Moving,
    pub air: &'a Air,
    pub view_proj: &'a Mat4,
    /// Ticks, for what keeps moving by itself.
    pub age: f32,
    /// The sections that can be seen, a bit each by chunk, and the lowest one's bottom.
    pub open: &'a Grid<u64>,
    pub min_y: i32,
    /// The player's own entity, and where its fishing line starts.
    pub me: i32,
    pub rod: [f32; 3],
    pub paper: &'a crate::maps::Paper<'a>,
}

impl Scene<'_> {
    /// Whether a thing can be seen from where the eye is: its feet's section or its head's.
    fn sees(&self, p: [f32; 3], height: f32) -> bool {
        let Some(mask) = self.open.get(p[0].floor() as i32 >> 4, p[2].floor() as i32 >> 4) else { return false };
        [p[1], p[1] + height].iter().any(|y| {
            let s = (y.floor() as i32 - self.min_y) >> 4;
            !(0..63).contains(&s) || mask >> s & 1 != 0
        })
    }
}

pub struct EntityRenderer {
    types: Arc<Vec<EntityType>>,
    armour: Vec<u16>,
    /// Scratch: where each part of the model at hand is.
    places: Vec<Place>,
}

/// What drawing items needs, and where they are seen from.
pub struct Things<'a> {
    pub items: &'a [Item],
    pub atlas: &'a Interface,
    pub models: &'a Models,
    pub moving: &'a Moving,
    pub eye: [f32; 3],
}

/// How a model stands and moves.
struct Pose {
    root: Place,
    walk: f32,
    swing: f32,
    head: [f32; 2],
    /// Struck with the right hand: how far along, 0..1.
    blow: f32,
    sneaking: bool,
    /// It sits on something.
    riding: bool,
    /// An armour stand's pose, what it has (arms 4, no plate 8), and its way.
    stand: Option<([[f32; 3]; 6], u8, f32)>,
    /// Holds something right, left.
    holds: [bool; 2],
    age: f32,
}

impl EntityRenderer {
    pub fn new(types: Arc<Vec<EntityType>>, armour: Vec<u16>) -> EntityRenderer {
        EntityRenderer { types, armour, places: Vec::new() }
    }

    /// This frame's entities into `draw`. `me` is the player's own entity, `names` whether to write
    /// names.
    pub fn prepare(&mut self, entities: &Entities, me: i32, names: bool, scene: &Scene, draw: &mut Draw) {
        let frustum = Frustum::new(scene.view_proj);
        let types = self.types.clone();
        let Ok(around) = entities.lock() else { return };
        let eye = scene.air.eye;
        // Shadows go together at the end, as names do: each way of drawing costs a change.
        let mut shadows: Vec<([f32; 3], f32)> = Vec::new();
        let mut tags: Vec<([f32; 3], &str, bool)> = Vec::new();
        for (id, e) in &around.map {
            let Some(ty) = types.get(e.kind as usize) else { continue };
            let mut p = e.at();
            if let Some(seat) = e.rides.and_then(|v| around.map.get(&v)) {
                p = seat_on(seat, types.get(seat.kind as usize), ty);
            }
            if *id == me || (0..3).map(|i| (p[i] - f64::from(eye[i])).powi(2)).sum::<f64>() > REACH * REACH {
                continue;
            }
            let p = p.map(|v| v as f32);
            let far = (0..3).map(|i| (p[i] - eye[i]).powi(2)).sum::<f32>();
            let (mut tall, mut wide) = (ty.height, ty.width.max(1.0));
            if ty.name.ends_with("_display") {
                // They may be anywhere near where they are.
                (tall, wide) = (4.0, 4.0);
            }
            if !scene.sees(p, tall) || !frustum.contains_box([p[0] - wide, p[1] - 0.5, p[2] - wide], [p[0] + wide, p[1] + tall + 1.0, p[2] + wide]) {
                continue;
            }
            // Players' names show, others' that should, or that are looked at.
            let marker = e.more.as_ref().is_some_and(|m| ty.name == "armor_stand" && m.flags & 16 != 0);
            let height = if marker { 0.0 } else { ty.height * if e.baby { 0.5 } else { 1.0 } };
            let name = if ty.category == 3 { around.names.get(&e.uuid).map(|n| n.0.as_str()).filter(|_| !e.invisible) } else { e.name.as_deref().filter(|_| e.name_shows) };
            if let Some(name) = name.filter(|_| names && *id != scene.me && far < if e.sneaking { 1024.0 } else { 4096.0 }) {
                tags.push(([p[0], p[1] + height + 0.5 - if e.sneaking { 0.25 } else { 0.0 }, p[2]], name, e.sneaking));
            }
            let at = [p[0], p[1] + ty.height * 0.85, p[2]].map(|v| v.floor() as i32);
            let (sky, block) = scene.world.light_at(at[0], at[1], at[2]).unwrap_or((15, 0));
            let mut light = scene.air.light(f32::from(sky), if e.burning { 15.0 } else { f32::from(block) });
            if e.hurt.is_some_and(|t| t.elapsed().as_millis() < 500) || e.dead.is_some() {
                // OverlayTexture: three tenths red.
                light = [light[0] * 0.7 + 0.3, light[1] * 0.7, light[2] * 0.7];
            }
            draw.phase(Phase::World);
            match ty.name.as_str() {
                "item" => {
                    self.lying(e, p, light, scene, draw);
                    shadows.push((p, 0.15));
                }
                "experience_orb" => orb(e, p, scene, draw),
                "falling_block" | "tnt" => {
                    let state = if ty.name == "tnt" && e.number != 0 { e.number } else { e.data };
                    whole_block(state, &Place::moved(p[0] - 0.5, p[1], p[2] - 0.5), light, scene, draw);
                }
                "text_display" | "block_display" | "item_display" => display(e, ty, p, light, scene, draw),
                "item_frame" | "glow_item_frame" => frame(e, ty, p, light, scene, draw),
                "painting" => painting(e, &around.paintings, p, scene, draw),
                "lightning_bolt" => bolt(*id, p, draw),
                "fishing_bobber" => bobber(e, p, light, &around, scene, draw),
                _ if e.invisible => {
                    // What it wears and holds still shows.
                    if e.worn.iter().any(Option::is_some) {
                        self.model(e, ty, p, light, scene, draw);
                    }
                    continue;
                }
                _ if ty.stands == Stands::Thrown => thrown(e, ty, p, light, scene, draw),
                _ => self.model(e, ty, p, light, scene, draw),
            }
            if ty.category != 0 && e.dead.is_none() {
                shadows.push((p, (ty.width * 0.6).min(1.0) * if e.baby { 0.5 } else { 1.0 }));
            }
            if e.burning {
                fire(p, ty, scene, draw);
            }
        }
        for t in &around.taken {
            // ItemPickupParticle: ever faster towards the middle of who takes it.
            let Some(by) = around.map.get(&t.by) else { continue };
            let (a, b) = (t.entity.at(), by.at());
            let k = (t.at.elapsed().as_secs_f64() / 0.15).min(1.0).powi(2);
            let tall = types.get(by.kind as usize).map_or(1.8, |t| f64::from(t.height)) * 0.45;
            let p = [0, 1, 2].map(|i| (a[i] + (b[i] + if i == 1 { tall } else { 0.0 } - a[i]) * k) as f32);
            let c = p.map(|v| v.floor() as i32);
            let (sky, block) = scene.world.light_at(c[0], c[1], c[2]).unwrap_or((15, 0));
            draw.phase(Phase::World);
            if t.orb {
                orb(&t.entity, p, scene, draw);
            } else {
                self.lying(&t.entity, p, scene.air.light(f32::from(sky), f32::from(block)), scene, draw);
            }
        }
        for (p, radius) in shadows {
            shadow(p, radius, scene, draw);
        }
        // The farthest first: they are seen through.
        let from = |p: &[f32; 3]| (0..3).map(|i| (p[i] - eye[i]).powi(2)).sum::<f32>();
        tags.sort_by(|a, b| from(&b.0).total_cmp(&from(&a.0)));
        for (p, name, sneaking) in tags {
            name_tag(p, name, sneaking, scene, draw);
        }
    }

    /// ItemEntityRenderer: it turns and bobs.
    fn lying(&self, e: &Entity, p: [f32; 3], light: [f32; 3], scene: &Scene, draw: &mut Draw) {
        let Some(item) = e.item else { return };
        let age = e.born.elapsed().as_secs_f32() * 20.0;
        let bob = (age / 10.0).sin() * 0.1 + 0.1;
        let lift = scene.items.get((item & (things::GLINT - 1)) as usize).map_or(0.25, |i| i.poses[2][7] * 0.25);
        let place = Place::all(&[Place::moved(p[0], p[1] + bob + lift, p[2]), Place::turned(1, (age / 20.0).to_degrees())]);
        things::item(draw, scene.items, scene.atlas, scene.models, scene.moving, item, Where::Ground, &place, &Place::HERE, light);
    }

    fn model(&mut self, e: &Entity, ty: &EntityType, p: [f32; 3], light: [f32; 3], scene: &Scene, draw: &mut Draw) {
        const PIXEL: f32 = 1.0 / 16.0;
        // Babies without a model of their own are half as big; slimes as big as they say.
        let small = e.more.as_ref().is_some_and(|m| ty.name == "armor_stand" && m.flags & 1 != 0);
        let grown = !(e.baby || small) || !ty.baby.is_empty();
        let size = match ty.name.as_str() {
            "slime" | "magma_cube" | "sulfur_cube" => e.number.clamp(1, 16) as f32,
            "phantom" => 1.0 + e.number.clamp(0, 64) as f32 * 0.15,
            "giant" => 6.0,
            _ if ty.category == 3 || ty.name == "mannequin" => 0.9375,
            _ => 1.0,
        };
        let s = if grown { size } else { size * 0.5 };
        let root = match ty.stands {
            // Models stand on their heads, their feet 1.501 blocks below the top (LivingEntityRenderer).
            Stands::Living | Stands::Dragon | Stands::Thrown => {
                let stand = ty.name == "armor_stand";
                let way = 180.0 - if stand { e.yaw } else { e.body } + if ty.stands == Stands::Dragon { 180.0 } else { 0.0 };
                let mut list = vec![Place::moved(p[0], p[1] + if e.sneaking && e.pose != 2 { -0.125 } else { 0.0 }, p[2])];
                let bed = e.bed.filter(|_| e.pose == 2).and_then(|b| match scene.blocks.get(scene.world.state(b[0], b[1], b[2])?).odd {
                    Odd::Bed(way) | Odd::Straw(way) => Some(way),
                    _ => None,
                });
                if e.pose == 2 {
                    // LivingEntityRenderer.setupRotations: on its back, its head on the pillow.
                    if let Some(way) = bed {
                        let [x, z] = [[0.0, 1.0], [-1.0, 0.0], [0.0, -1.0], [1.0, 0.0]][usize::from(way)];
                        let off = ty.height * 0.9 - 0.1;
                        list.push(Place::moved(-x * off, 0.0, -z * off));
                    }
                    let turn = bed.map_or(e.body, |w| [90.0, 0.0, 270.0, 180.0][usize::from(w)]);
                    list.extend([Place::turned(1, turn), Place::turned(2, 90.0), Place::turned(1, 270.0)]);
                } else {
                    list.push(Place::turned(1, way));
                }
                if ty.category == 3 && e.pose == 1 {
                    // AvatarRenderer.setupRotations: gliding and swimming, flat along the way.
                    list.push(Place::turned(0, -90.0 - e.pitch));
                } else if ty.category == 3 && matches!(e.pose, 3 | 4) {
                    let c = [p[0], p[1] + 0.4, p[2]].map(|v| v.floor() as i32);
                    let wet = scene.world.state(c[0], c[1], c[2]).is_some_and(|s| scene.models.look(s).fluid.is_water());
                    list.extend([Place::turned(0, -90.0 - if wet { e.pitch } else { 0.0 }), Place::moved(0.0, -1.0, 0.3)]);
                }
                if let Some(t) = e.dead {
                    // It falls over.
                    list.push(Place::turned(2, ((t / 20.0 * 1.6).sqrt().min(1.0)) * 90.0));
                }
                list.extend([Place::scaled(-s, -s, s), Place::moved(0.0, -1.501, 0.0), Place::scaled(PIXEL, PIXEL, PIXEL)]);
                Place::all(&list)
            }
            Stands::Boat | Stands::Minecart => Place::all(&[
                Place::moved(p[0], p[1] + 0.375, p[2]),
                Place::turned(1, 180.0 - e.yaw),
                Place::scaled(-PIXEL, -PIXEL, PIXEL),
                Place::turned(1, if ty.stands == Stands::Boat { 90.0 } else { 0.0 }),
            ]),
            Stands::Arrow => Place::all(&[
                Place::moved(p[0], p[1], p[2]),
                Place::turned(1, e.yaw - 90.0),
                Place::turned(2, e.pitch + if ty.name == "trident" { 90.0 } else { 0.0 }),
                Place::scaled(PIXEL, PIXEL, PIXEL),
            ]),
            Stands::Floats => Place::all(&[Place::moved(p[0], p[1], p[2]), Place::turned(1, -e.yaw), Place::turned(0, e.pitch), Place::scaled(-PIXEL, -PIXEL, PIXEL)]),
        };
        let pose = Pose {
            root,
            walk: e.walk,
            swing: e.swing.min(1.0),
            head: [if matches!(e.pose, 1 | 3) { -core::f32::consts::FRAC_PI_4 } else if e.pose == 2 { 0.0 } else { e.pitch.to_radians() }, ((e.head_yaw - e.body + 180.0).rem_euclid(360.0) - 180.0).to_radians()],
            blow: e.blow.map_or(0.0, |t| t / 6.0),
            sneaking: e.sneaking && e.pose != 2,
            riding: e.rides.is_some(),
            stand: e.more.as_ref().filter(|_| ty.name == "armor_stand").map(|m| (m.parts, m.flags, e.yaw)),
            holds: [e.worn[0].is_some(), e.worn[1].is_some()],
            age: scene.age,
        };
        let layers = if e.baby && !ty.baby.is_empty() { &ty.baby } else { &ty.grown };
        let person = ty.category == 3 || matches!(ty.name.as_str(), "mannequin" | "zombie" | "husk" | "drowned" | "skeleton" | "stray" | "wither_skeleton" | "bogged" | "parched" | "piglin" | "piglin_brute" | "zombified_piglin" | "zombie_villager" | "armor_stand");
        let things = Things { items: scene.items, atlas: scene.atlas, models: scene.models, moving: scene.moving, eye: scene.air.eye };
        let looks = Looks { look: e.look, tame: e.tame, sheared: e.sheared, skin: e.skin.map_or_else(|| crate::skins::default(e.uuid), Skin::number), layers: if e.invisible { &[] } else { layers }, body: layers };
        self.dressed(&looks, &e.worn, person && !e.baby, &pose, light, &things, draw);
        if ty.stands == Stands::Boat && !ty.name.contains("raft") {
            // No water shows inside.
            let w = scene.atlas.sprites.get("white").map_or([0; 4], |s| s.at);
            let at = |x: f32, z: f32| Vertex::of(pose.root.point([x, -3.0, z]), f32::from(w[0]) + 2.0, f32::from(w[1]) + 2.0, [255; 4]);
            draw.quad(Img::Atlas, Mode::Mask, [at(-14.0, -8.0), at(14.0, -8.0), at(14.0, 8.0), at(-14.0, 8.0)]);
        }
        // What carts and riders carry.
        if ty.stands == Stands::Minecart {
            let state = match ty.name.as_str() {
                "chest_minecart" => "chest",
                "tnt_minecart" => "tnt",
                "furnace_minecart" => "furnace",
                "hopper_minecart" => "hopper",
                "spawner_minecart" => "spawner",
                "command_block_minecart" => "command_block",
                _ => return,
            };
            let Some(item) = scene.items.iter().position(|i| i.key == state) else { return };
            let place = Place::all(&[Place::moved(p[0], p[1] + 0.375, p[2]), Place::turned(1, 180.0 - e.yaw), Place::scaled(0.75, 0.75, 0.75), Place::moved(0.0, if state == "hopper" { 0.0625 } else { 0.375 }, 0.0), Place::turned(1, 90.0)]);
            things::item(draw, scene.items, scene.atlas, scene.models, scene.moving, item as i32, Where::Plain, &place, &Place::HERE, light);
        }
    }

    /// A model with what it wears and holds.
    #[allow(clippy::too_many_arguments)]
    fn dressed(&mut self, looks: &Looks, worn: &[Option<i32>; 8], person: bool, pose: &Pose, light: [f32; 3], things: &Things, draw: &mut Draw) {
        let mut hand = None;
        let bodies = &things.models.bodies;
        for layer in looks.layers {
            let Some(model) = looks.model(layer, worn).and_then(|m| bodies.get(m as usize)) else { continue };
            let dye = |c: [u8; 3]| std::array::from_fn(|i| light[i] * f32::from(c[i]) / 255.0);
            let light = match layer.tint {
                _ if layer.shine == 1 => [1.0; 3],
                1 => dye(crate::fixtures::dye(looks.look[3] as usize)),
                2 => dye(WOOL[(looks.look[3] & 15) as usize]),
                3 => dye(crate::fixtures::dye(looks.look[1] as usize)),
                4 => dye(crate::fixtures::dye(looks.look[2] as usize)),
                _ => light,
            };
            draw_model(model, &mut self.places, pose, light, things.eye, if layer.shine == 2 { Mode::BlendSolid } else { Mode::Solid }, draw);
            if hand.is_none() {
                hand = Some(hands(model, &self.places));
            }
        }
        // Somebody invisible still has hands.
        if hand.is_none()
            && let Some(model) = looks.body.first().and_then(|l| looks.model(l, worn)).and_then(|m| bodies.get(m as usize))
        {
            place_model(model, &mut self.places, pose);
            hand = Some(hands(model, &self.places));
        }
        // Armour, which fits anything with a person's shape.
        if person {
            for item in worn[2..6].iter().flatten() {
                let shines = item & things::GLINT != 0;
                let Some((place, stuff)) = things.items.get((*item & (things::GLINT - 1)) as usize).and_then(|i| i.worn) else { continue };
                let n = self.armour.get(stuff as usize * 4 + place as usize).copied().unwrap_or(0xFFFF);
                let Some(model) = bodies.get(n as usize) else { continue };
                // Undyed leather is brown.
                let light = if stuff == 0 { [light[0] * 0.627, light[1] * 0.396, light[2] * 0.251] } else { light };
                draw_model(model, &mut self.places, pose, light, things.eye, Mode::Solid, draw);
                if shines {
                    let s = 0.18 + 0.12 * (pose.age * 0.12).sin();
                    draw_model(model, &mut self.places, pose, [s * 0.6, s * 0.3, s], things.eye, Mode::Glint, draw);
                }
            }
            // A block or a head on the head (CustomHeadLayer).
            if let Some(item) = worn[5].map(|i| i & (things::GLINT - 1)).filter(|i| things.items.get(*i as usize).is_some_and(|i| i.worn.is_none() && !matches!(i.shape, crate::pack::Shape::Flat(_))))
                && let Some(model) = looks.body.first().and_then(|l| looks.model(l, worn)).and_then(|m| bodies.get(m as usize))
                && let Some(head) = model.iter().position(|p| p.moves == Moves::Head)
            {
                place_model(model, &mut self.places, pose);
                let is_head = matches!(things.items[item as usize].shape, crate::pack::Shape::Body(..));
                let s = if is_head { 1.1875 } else { 0.625 };
                let at = Place::all(&[self.places[head], Place::scaled(16.0, 16.0, 16.0), Place::moved(0.0, if is_head { 0.0 } else { -0.25 }, 0.0), Place::turned(1, if is_head { 0.0 } else { 180.0 }), Place::scaled(s, -s, -s), Place::moved(0.0, if is_head { 0.5 } else { 0.0 }, 0.0)]);
                things::item(draw, things.items, things.atlas, things.models, things.moving, item, Where::Plain, &at, &Place::HERE, light);
            }
        }
        // ItemInHandLayer.
        for (side, place) in hand.into_iter().flatten().enumerate() {
            let (Some(item), Some(place)) = (worn[side], place) else { continue };
            let left = if side == 1 { -1.0 } else { 1.0 };
            let at = Place::all(&[place, Place::scaled(16.0, 16.0, 16.0), Place::turned(0, -90.0), Place::turned(1, 180.0), Place::moved(left / 16.0, 0.125, -0.625)]);
            let pose = if side == 1 { Where::HandLeft } else { Where::Hand };
            things::item(draw, things.items, things.atlas, things.models, things.moving, item, pose, &at, &Place::HERE, light);
        }
    }

    /// The player's figure in the inventory: its feet's middle and size in the interface's pixels,
    /// and what it wears as entities do (InventoryScreen.renderEntityInInventory).
    #[allow(clippy::too_many_arguments)]
    pub fn figure(&mut self, player: &EntityType, skin: u16, (x, y, tall): (f32, f32, f32), worn: &[Option<i32>; 8], age: f32, mut things: Things, draw: &mut Draw) {
        let s = tall / 1.8;
        // It looks about a little, as Java's follows the mouse.
        let (yaw, pitch) = ((age * 0.013).sin() * 25.0, (age * 0.009).sin() * 8.0);
        let root = Place::all(&[
            Place::moved(x, y, 0.0),
            Place::scaled(s, -s, s),
            Place::turned(0, -pitch),
            Place::turned(1, 180.0 - yaw * 0.6),
            Place::scaled(-1.0, -1.0, 1.0),
            Place::moved(0.0, -1.501, 0.0),
            Place::scaled(1.0 / 16.0, 1.0 / 16.0, 1.0 / 16.0),
        ]);
        let pose = Pose { root, walk: 0.0, swing: 0.0, head: [pitch.to_radians(), (yaw * 0.4).to_radians()], blow: 0.0, sneaking: false, riding: false, stand: None, holds: [worn[0].is_some(), worn[1].is_some()], age };
        things.eye = [x, y, 10_000.0];
        draw.phase(Phase::Figure);
        let looks = Looks { look: [0; 4], tame: false, sheared: false, skin, layers: &player.grown, body: &player.grown };
        self.dressed(&looks, worn, true, &pose, [1.0; 3], &things, draw);
    }

    /// One of the player's own arms, with nothing in the hand (PlayerRenderer.renderRightHand).
    #[allow(clippy::too_many_arguments)]
    pub fn arm(&self, models: &Models, player: &EntityType, skin: u16, left: bool, place: &Place, turn: &Place, light: [f32; 3], draw: &mut Draw) {
        let Some(model) = player.grown.first().and_then(|l| l.models.get(skin as usize)).and_then(|m| models.bodies.get(m.0 as usize)) else { return };
        let Some(arm) = model.iter().position(|p| p.moves == if left { Moves::ArmOpposite } else { Moves::Arm }) else { return };
        let mut places = vec![None; model.len()];
        for (i, part) in model.iter().enumerate() {
            let p = &part.pose;
            let outer = match part.parent {
                _ if i == arm => *place,
                Some(q) => match places[q as usize] {
                    Some(p) => p,
                    None => continue,
                },
                None => continue,
            };
            let own = [p[3], p[4], p[5] + if i != arm { 0.0 } else if left { -0.1 } else { 0.1 }];
            let here = outer.mul(&Place::pose([p[0] / 16.0, p[1] / 16.0, p[2] / 16.0], own, [p[6], p[7], p[8]]));
            places[i] = Some(here);
            sides(part, &here.mul(&Place::scaled(1.0 / 16.0, 1.0 / 16.0, 1.0 / 16.0)), turn, light, Some([0.0; 3]), Img::Entities, Mode::Solid, draw);
        }
    }
}

/// What decides which models an entity is drawn with.
struct Looks<'a> {
    look: [i32; 4],
    tame: bool,
    sheared: bool,
    skin: u16,
    layers: &'a [Layer],
    /// The same, even if nobody can see them.
    body: &'a [Layer],
}

impl Looks<'_> {
    fn model(&self, l: &Layer, worn: &[Option<i32>; 8]) -> Option<u16> {
        let shown = match l.when {
            1 => self.tame,
            2 => !self.sheared,
            3 => worn[7].is_some(),
            // Nitwits have no level.
            4 => !matches!(self.look[1], 0 | 11),
            5 => self.look[3] != 0,
            _ => true,
        };
        let n = match l.pick {
            Pick::First => 0,
            Pick::Variant => self.look[0],
            Pick::Second => self.look[1],
            Pick::Third => self.look[2],
            Pick::Skin => i32::from(self.skin),
            Pick::BodyItem => {
                let item = worn[6]? & (things::GLINT - 1);
                l.models.iter().position(|m| i32::from(m.1) == item)? as i32
            }
            Pick::Wolf => self.look[0] * 3 + i32::from(self.tame),
            // Panda.getVariant: two of the genes show only when there are two of them.
            Pick::Gene => if matches!(self.look[0], 4 | 5) && self.look[0] != self.look[1] { 0 } else { self.look[0] },
        };
        // A number from a newer game: the first will do.
        l.models.get(n as usize).or(l.models.first()).map(|m| m.0).filter(|m| shown && *m != 0xFFFF)
    }
}

fn hands(model: &[EntityPart], places: &[Place]) -> [Option<Place>; 2] {
    let part = |m: &[Moves]| model.iter().position(|p| m.contains(&p.moves)).map(|i| places[i]);
    [part(&[Moves::Arm, Moves::ArmForward]), part(&[Moves::ArmOpposite])]
}

/// Where something sits on another: the top of it, less how far in it sits (EntityAttachments).
/// How far above a thing's place somebody's feet are who sits on it.
pub fn seat_height(s: &EntityType, ty: &EntityType) -> f64 {
    let top = match s.name.as_str() {
        n if matches!(s.stands, Stands::Boat) => if n.contains("raft") { 0.5 } else { 0.1875 },
        _ if s.stands == Stands::Minecart => 0.1875,
        "horse" | "skeleton_horse" | "zombie_horse" => 1.44,
        "donkey" | "mule" => 1.11,
        "pig" => 0.87,
        "camel" | "camel_husk" => 2.0,
        "strider" => 1.6,
        _ => s.height,
    };
    let deep = if ty.category == 3 || ty.name.ends_with("_display") || ty.name == "item" { if ty.category == 3 { 0.6 } else { 0.0 } } else if ty.height > 1.0 { 0.7 } else { 0.0 };
    f64::from(top - deep)
}

/// Where somebody sits.
fn seat_on(seat: &Entity, seat_type: Option<&EntityType>, ty: &EntityType) -> [f64; 3] {
    let mut p = seat.at();
    let Some(s) = seat_type else { return p };
    p[1] += seat_height(s, ty);
    if s.stands == Stands::Boat {
        // One sits a little behind the middle.
        let (sin, cos) = f64::from(seat.yaw).to_radians().sin_cos();
        let back = if s.name.contains("chest") { 0.15 } else { 0.0 };
        (p[0], p[2]) = (p[0] - sin * back, p[2] + cos * back);
    }
    p
}

/// A block's model by itself.
fn whole_block(state: i32, place: &Place, light: [f32; 3], scene: &Scene, draw: &mut Draw) {
    let look = scene.models.look(state as u16);
    things::block_sides(draw, scene.models.quads(&look, |_| 0).map(|q| (q, [255; 3])), scene.models, scene.moving, place, &Place::HERE, light);
    if let Some(f) = usize::from(look.fixture).checked_sub(1).and_then(|i| scene.models.fixtures.get(i)).filter(|f| !matches!(f.what, crate::pack::What::Table)) {
        for m in &f.models {
            bare(scene.models, *m, &place.mul(&f.places[0]), light, Some(scene.air.eye), draw);
        }
    }
}

/// The eye's way as turns: what always faces it has these.
fn towards_eye(p: [f32; 3], eye: [f32; 3]) -> (f32, f32) {
    let d: [f32; 3] = std::array::from_fn(|i| eye[i] - p[i]);
    (d[0].atan2(d[2]).to_degrees(), -d[1].atan2((d[0] * d[0] + d[2] * d[2]).sqrt()).to_degrees())
}

/// ThrownItemRenderer.
fn thrown(e: &Entity, ty: &EntityType, p: [f32; 3], light: [f32; 3], scene: &Scene, draw: &mut Draw) {
    let Some(item) = e.item else { return };
    let (yaw, pitch) = towards_eye(p, scene.air.eye);
    let (s, bright) = match ty.name.as_str() {
        "fireball" | "dragon_fireball" => (3.0, true),
        "small_fireball" => (0.75, true),
        _ => (1.0, false),
    };
    let place = Place::all(&[Place::moved(p[0], p[1] + ty.height * 0.5, p[2]), Place::turned(1, yaw), Place::turned(0, pitch), Place::scaled(s, s, s)]);
    things::item(draw, scene.items, scene.atlas, scene.models, scene.moving, item, Where::Ground, &place, &Place::HERE, if bright { [1.0; 3] } else { light });
}

/// DisplayRenderer.
fn display(e: &Entity, ty: &EntityType, p: [f32; 3], light: [f32; 3], scene: &Scene, draw: &mut Draw) {
    let Some(m) = &e.more else { return };
    let far = (0..3).map(|i| (p[i] - scene.air.eye[i]).powi(2)).sum::<f32>().sqrt();
    if far > m.reach * 64.0 {
        return;
    }
    let light = if m.bright >= 0 { scene.air.light((m.bright >> 20 & 15) as f32, (m.bright >> 4 & 15) as f32) } else { light };
    let (to_yaw, to_pitch) = towards_eye(p, scene.air.eye);
    let (yaw, pitch) = match m.billboard {
        1 => (to_yaw, e.pitch),
        2 => (-e.yaw, to_pitch),
        3 => (to_yaw, to_pitch),
        _ => (-e.yaw, e.pitch),
    };
    let place = Place::all(&[Place::moved(p[0], p[1], p[2]), Place::turned(1, yaw), Place::turned(0, pitch), m.now().place()]);
    match ty.name.as_str() {
        "block_display" => whole_block(e.number, &place, light, scene, draw),
        "item_display" => {
            let Some(item) = e.item else { return };
            let at = match m.turn {
                1 => Where::HandLeft,
                2 => Where::Hand,
                3 => Where::OwnLeft,
                4 => Where::Own,
                7 => Where::Ground,
                8 => Where::Fixed,
                _ => Where::Plain,
            };
            things::item(draw, scene.items, scene.atlas, scene.models, scene.moving, item, at, &place.mul(&Place::turned(1, 180.0)), &Place::HERE, light);
        }
        _ => {
            // TextDisplayRenderer.
            let lines = things::wrap(scene.atlas, &m.text, m.wide as f32);
            let wide = lines.iter().map(|l| things::width(scene.atlas, l)).fold(0.0, f32::max);
            let tall = lines.len() as f32 * 10.0;
            let place = place.mul(&Place::scaled(0.025, -0.025, 0.025)).mul(&Place::moved(1.0 - wide / 2.0, -tall, 0.0));
            let see_through = m.flags & 2 != 0;
            let alpha = m.opacity as u8;
            let back = if m.flags & 4 != 0 { 0x4000_0000 } else { m.back as u32 };
            let light = light.map(|l| (l * 255.0).min(255.0) as u8);
            draw.phase(Phase::Late);
            let mode = if see_through { Mode::Sky } else { Mode::Blend };
            if back >> 24 > 0 {
                let c = [(back >> 16) as u8, (back >> 8) as u8, back as u8, (back >> 24) as u8];
                let c = [things::scaled(c[0], light[0]), things::scaled(c[1], light[1]), things::scaled(c[2], light[2]), c[3]];
                things::patch(draw, scene.atlas, &place.mul(&Place::moved(0.0, 0.0, -0.1)), [-1.0, -1.0, wide, tall], c, mode);
            }
            for (i, l) in lines.iter().enumerate() {
                let x = match m.flags & 24 {
                    8 => 0.0,
                    16 => wide - things::width(scene.atlas, l),
                    _ => ((wide - things::width(scene.atlas, l)) / 2.0).floor(),
                };
                let y = i as f32 * 10.0;
                if m.flags & 1 != 0 {
                    things::words(draw, scene.atlas, l, &place, x + 1.0, y + 1.0, [64, 64, 64, alpha], light.map(|v| v / 4), true, mode, scene.age);
                }
                let place = place.mul(&Place::moved(0.0, 0.0, 0.1));
                things::words(draw, scene.atlas, l, &place, x, y, [255, 255, 255, alpha], light, true, mode, scene.age);
            }
            draw.phase(Phase::World);
        }
    }
}

/// EntityRenderer.submitNameTag: faint through walls, clear where it can be seen.
fn name_tag(p: [f32; 3], name: &str, sneaking: bool, scene: &Scene, draw: &mut Draw) {
    let eye = scene.air.eye;
    let (yaw, pitch) = towards_eye(p, eye);
    let place = Place::all(&[Place::moved(p[0], p[1], p[2]), Place::turned(1, yaw), Place::turned(0, pitch), Place::scaled(0.025, -0.025, 0.025)]);
    draw.phase(Phase::Late);
    for (i, line) in name.lines().enumerate() {
        let wide = things::width(scene.atlas, line);
        let (x, y) = (-(wide / 2.0).floor(), i as f32 * 10.0);
        let mode = if sneaking { Mode::Blend } else { Mode::Sky };
        things::patch(draw, scene.atlas, &place, [x - 1.0, y - 1.0, x + wide, y + 9.0], [0, 0, 0, 64], mode);
        things::words(draw, scene.atlas, line, &place, x, y, [255, 255, 255, 32], [255; 3], true, mode, scene.age);
        if !sneaking {
            things::words(draw, scene.atlas, line, &place.mul(&Place::moved(0.0, 0.0, 0.4)), x, y, [255, 255, 255, 255], [255; 3], true, Mode::Blend, scene.age);
        }
    }
    draw.phase(Phase::World);
}

/// Which way a side looks: degrees about the up axis, for the sides of a block.
fn hangs(side: i32) -> ([f32; 3], f32, f32) {
    match side {
        0 => ([0.0, -1.0, 0.0], 90.0, 180.0),
        1 => ([0.0, 1.0, 0.0], -90.0, 180.0),
        2 => ([0.0, 0.0, -1.0], 0.0, 0.0),
        4 => ([-1.0, 0.0, 0.0], 0.0, 90.0),
        5 => ([1.0, 0.0, 0.0], 0.0, 270.0),
        _ => ([0.0, 0.0, 1.0], 0.0, 180.0),
    }
}

/// ItemFrameRenderer.
fn frame(e: &Entity, ty: &EntityType, p: [f32; 3], light: [f32; 3], scene: &Scene, draw: &mut Draw) {
    let Some(m) = &e.more else { return };
    let glows = ty.name.starts_with("glow");
    let light = if glows { light.map(|l| l.max(0.35)) } else { light };
    let (d, tip, way) = hangs(m.side);
    let place = Place::all(&[Place::moved(p[0] + d[0] * 0.46875, p[1] + d[1] * 0.46875, p[2] + d[2] * 0.46875), Place::turned(0, tip), Place::turned(1, way)]);
    if !e.invisible {
        let corner = place.mul(&Place::moved(-0.5, -0.5, -0.5));
        things::block_sides(draw, scene.models.frames[usize::from(glows) + if e.map.is_some() { 2 } else { 0 }].iter().map(|q| (q, [255; 3])), scene.models, scene.moving, &corner, &Place::HERE, light);
    }
    let Some(item) = e.item else { return };
    let out = Place::moved(0.0, 0.0, if e.invisible { 0.5 } else { 0.4375 });
    if let Some(id) = e.map {
        let k = 1.0 / 128.0;
        let place = Place::all(&[place, out, Place::turned(2, (m.turn % 4) as f32 * 90.0 + 180.0), Place::scaled(k, k, k), Place::moved(-64.0, -64.0, -1.0)]);
        scene.paper.map(id, true, &place, if glows { [1.0; 3] } else { light }, draw);
        return;
    }
    let place = Place::all(&[place, out, Place::turned(2, m.turn as f32 * 45.0), Place::scaled(0.5, 0.5, 0.5)]);
    things::item(draw, scene.items, scene.atlas, scene.models, scene.moving, item, Where::Fixed, &place, &Place::HERE, if glows { [1.0; 3] } else { light });
}

/// PaintingRenderer.
fn painting(e: &Entity, names: &[String], p: [f32; 3], scene: &Scene, draw: &mut Draw) {
    let (Some(m), Some(name)) = (&e.more, names.get(e.number.max(0) as usize)) else { return };
    let short = name.strip_prefix("minecraft:").unwrap_or(name);
    let pictures = &scene.models.pictures;
    let (Some(front), Some(back)) = (pictures.get(&format!("painting/{short}")), pictures.get("painting/back")) else { return };
    let (_, _, way) = hangs(m.side);
    let place = Place::all(&[Place::moved(p[0], p[1], p[2]), Place::turned(1, way)]);
    let [u, v, w, h] = front.map(f32::from);
    let (bu, bv) = (f32::from(back[0]), f32::from(back[1]));
    let (wide, tall) = (w / 16.0, h / 16.0);
    let thick = 1.0 / 32.0;
    let seen = place.point([0.0, 0.0, -1.0]);
    // A piece a block, each in its own light.
    for j in 0..tall.ceil() as i32 {
        for i in 0..wide.ceil() as i32 {
            let (x0, y0) = (i as f32 - wide / 2.0, j as f32 - tall / 2.0);
            let (x1, y1) = ((x0 + 1.0).min(wide / 2.0), (y0 + 1.0).min(tall / 2.0));
            let mid = place.point([(x0 + x1) / 2.0, (y0 + y1) / 2.0, -0.1]).map(|v| v.floor() as i32);
            let (sky, block) = scene.world.light_at(mid[0], mid[1], mid[2]).unwrap_or((15, 0));
            let n: [f32; 3] = std::array::from_fn(|i| seen[i] - p[i]);
            let c = things::lit(scene.air.light(f32::from(sky), f32::from(block)), things::lamps(n));
            // The front looks along -z here, so its left is at the far x.
            let at = |x: f32, y: f32| Vertex::of(place.point([x, y, -thick]), u + (wide / 2.0 - x) * 16.0, v + (tall / 2.0 - y) * 16.0, c);
            draw.quad(Img::Entities, Mode::Solid, [at(x1, y0), at(x0, y0), at(x0, y1), at(x1, y1)]);
            let edge = |a: [f32; 2], b: [f32; 2], draw: &mut Draw| {
                let t = |p: [f32; 2], z: f32, s: f32, t: f32| Vertex::of(place.point([p[0], p[1], z]), bu + s * 16.0, bv + t, c);
                draw.quad(Img::Entities, Mode::Solid, [t(a, -thick, 0.01, 0.1), t(a, thick, 0.01, 0.9), t(b, thick, 0.99, 0.9), t(b, -thick, 0.99, 0.1)]);
            };
            if i == 0 {
                edge([x0, y0], [x0, y1], draw);
            }
            if x1 >= wide / 2.0 {
                edge([x1, y0], [x1, y1], draw);
            }
            if j == 0 {
                edge([x0, y0], [x1, y0], draw);
            }
            if y1 >= tall / 2.0 {
                edge([x0, y1], [x1, y1], draw);
            }
        }
    }
}

/// LightningBoltRenderer, more or less: a bright crooked line down from the sky.
fn bolt(id: i32, p: [f32; 3], draw: &mut Draw) {
    let mut random = crate::math::Random::new(i64::from(id));
    draw.phase(Phase::Late);
    for wide in [0.35f32, 0.2, 0.08] {
        let mut random = random.clone();
        let (mut x, mut z) = (p[0], p[2]);
        for n in 0..8 {
            let (nx, nz) = (x + random.between(-2.5, 2.5), z + random.between(-2.5, 2.5));
            let (y0, y1) = (p[1] + n as f32 * 16.0, p[1] + n as f32 * 16.0 + 16.0);
            for (dx, dz) in [(wide, 0.0), (0.0, wide)] {
                let at = |x: f32, y: f32, z: f32| Vertex::of([x, y, z], 1.0, 1.0, [115, 115, 128, 90]);
                draw.quad(Img::Atlas, Mode::SkyGlow, [at(x - dx, y0, z - dz), at(x + dx, y0, z + dz), at(nx + dx, y1, nz + dz), at(nx - dx, y1, nz - dz)]);
            }
            (x, z) = (nx, nz);
        }
    }
    let _ = random.float();
    draw.phase(Phase::World);
}

/// FishingHookRenderer: the bobber, and the line to its owner's hand.
fn bobber(e: &Entity, p: [f32; 3], light: [f32; 3], around: &Around, scene: &Scene, draw: &mut Draw) {
    let Some([u, v, w, h]) = scene.models.pictures.get("entity/fishing/fishing_hook").map(|p| p.map(f32::from)) else { return };
    let (right, up) = facing(p, scene.air.eye);
    let c = things::lit(light, 1.0);
    let at = |a: f32, b: f32, s: f32, t: f32| Vertex::of(std::array::from_fn(|i| p[i] + (right[i] * a + up[i] * b) * 0.5), u + s * w, v + t * h, c);
    draw.quad(Img::Entities, Mode::Solid, [at(-0.5, 0.0, 0.0, 1.0), at(0.5, 0.0, 1.0, 1.0), at(0.5, 1.0, 1.0, 0.0), at(-0.5, 1.0, 0.0, 0.0)]);
    // From the owner's hand, or from in front of the eye when it is the player.
    let hand = match around.map.get(&e.data) {
        Some(o) if e.data != scene.me => {
            let (s, c) = o.body.to_radians().sin_cos();
            let a = o.at().map(|v| v as f32);
            [a[0] - c * 0.35 - s * 0.8, a[1] + 1.1, a[2] - s * 0.35 + c * 0.8]
        }
        _ => scene.rod,
    };
    let (from, to) = (hand, [p[0], p[1] + 0.25, p[2]]);
    let point = |t: f32| -> [f32; 3] { [from[0] + (to[0] - from[0]) * t, from[1] + (to[1] - from[1]) * (t * t + t) * 0.5, from[2] + (to[2] - from[2]) * t] };
    for n in 0..16 {
        let (a, b) = (point(n as f32 / 16.0), point((n + 1) as f32 / 16.0));
        let far = (0..3).map(|i| (a[i] - scene.air.eye[i]).powi(2)).sum::<f32>().sqrt();
        let half = (far * 0.0012).max(0.002);
        let side = |p: [f32; 3], s: f32| Vertex::of([p[0] + right[0] * half * s, p[1] + half * s, p[2] + right[2] * half * s], 1.0, 1.0, [0, 0, 0, 255]);
        draw.quad(Img::Atlas, Mode::Solid, [side(a, -1.0), side(a, 1.0), side(b, 1.0), side(b, -1.0)]);
    }
}

/// A model just as it is made, at `place`.
pub fn bare(models: &Models, model: u16, place: &Place, light: [f32; 3], eye: Option<[f32; 3]>, draw: &mut Draw) {
    let Some(parts) = models.bodies.get(model as usize) else { return };
    let mut places: [Place; 32] = [*place; 32];
    for (i, part) in parts.iter().enumerate().take(32) {
        let p = &part.pose;
        let outer = part.parent.map_or(*place, |q| places[q as usize & 31]);
        places[i] = outer.mul(&Place::pose([p[0], p[1], p[2]], [p[3], p[4], p[5]], [p[6], p[7], p[8]]));
        sides(part, &places[i], &Place::HERE, light, eye, Img::Entities, Mode::Solid, draw);
    }
}

/// As [`bare`], in the hand's space: `turn` takes its directions to the lamps.
pub fn bare_turned(models: &Models, model: u16, place: &Place, turn: &Place, light: [f32; 3], draw: &mut Draw) {
    let Some(parts) = models.bodies.get(model as usize) else { return };
    let mut places: [Place; 32] = [*place; 32];
    for (i, part) in parts.iter().enumerate().take(32) {
        let p = &part.pose;
        let outer = part.parent.map_or(*place, |q| places[q as usize & 31]);
        places[i] = outer.mul(&Place::pose([p[0], p[1], p[2]], [p[3], p[4], p[5]], [p[6], p[7], p[8]]));
        sides(part, &places[i], turn, light, Some([0.0; 3]), Img::Entities, Mode::Solid, draw);
    }
}

/// A part's sides. What can be is worked out in the part's own space: which sides face the eye, and
/// how the lamps fall on them. (No roots: this processor has none.)
#[allow(clippy::too_many_arguments)]
pub fn sides(part: &EntityPart, place: &Place, turn: &Place, light: [f32; 3], eye: Option<[f32; 3]>, img: Img, mode: Mode, draw: &mut Draw) {
    if part.quads.is_empty() || place.0.iter().all(|r| r[..3] == [0.0; 3]) {
        return;
    }
    let m = &place.0;
    // Columns: what the part's own directions become. Their length is the model's scale, squared here.
    let dot = |i: usize, v: [f32; 3]| m[0][i] * v[0] + m[1][i] * v[1] + m[2][i] * v[2];
    let size = dot(0, [m[0][0], m[1][0], m[2][0]]).max(1.0e-12);
    let all = eye.is_none();
    let eye = eye.unwrap_or_default();
    let away = [eye[0] - m[0][3], eye[1] - m[1][3], eye[2] - m[2][3]];
    let eye: [f32; 3] = std::array::from_fn(|i| dot(i, away) / size);
    // The lamps, brought into the part's space: turned back, and evened out for its scale.
    let even = 0.6 * fast_inverse_root(size);
    let lamp = |l: [f32; 3]| -> [f32; 3] {
        let t = &turn.0;
        let l = std::array::from_fn(|i| t[0][i] * l[0] + t[1][i] * l[1] + t[2][i] * l[2]);
        std::array::from_fn(|i| dot(i, l) * even)
    };
    let (a, b) = (lamp([0.1617, 0.8085, -0.5659]), lamp([-0.1617, 0.8085, 0.5659]));
    let light = light.map(|l| l.min(1.0) * 255.0);
    let Some(room) = draw.room(part.quads.len()) else { return };
    let mut n = 0;
    for q in &part.quads {
        let (w, c) = (q.normal, q.corners[0].0);
        if !all && w[0] * (eye[0] - c[0]) + w[1] * (eye[1] - c[1]) + w[2] * (eye[2] - c[2]) <= 0.0 {
            continue;
        }
        let on = |l: &[f32; 3]| (w[0] * l[0] + w[1] * l[1] + w[2] * l[2]).max(0.0);
        let shade = (0.4 + on(&a) + on(&b)).min(1.0);
        let color = [(light[0] * shade) as u8, (light[1] * shade) as u8, (light[2] * shade) as u8, 255];
        let to = &mut room[n];
        for (v, (p, uv)) in to.iter_mut().zip(&q.corners) {
            v.pos = place.point(*p);
            v.uv = *uv;
            v.layer = 0;
            v.color = color;
        }
        n += 1;
    }
    draw.took(img, mode, n);
}

/// One over the root of `x`, near enough for light.
fn fast_inverse_root(x: f32) -> f32 {
    let y = f32::from_bits(0x5F37_59DF - (x.to_bits() >> 1));
    let y = y * (1.5 - 0.5 * x * y * y);
    y * (1.5 - 0.5 * x * y * y)
}

/// One model's sides.
fn draw_model(model: &[EntityPart], places: &mut Vec<Place>, pose: &Pose, light: [f32; 3], eye: [f32; 3], mode: Mode, draw: &mut Draw) {
    place_model(model, places, pose);
    for (part, place) in model.iter().zip(places.iter()) {
        sides(part, place, &Place::HERE, light, Some(eye), Img::Entities, mode, draw);
    }
}

/// Where a model's parts are, in its pose.
fn place_model(model: &[EntityPart], places: &mut Vec<Place>, pose: &Pose) {
    let leg = (pose.walk * 0.6662).cos() * 1.4 * pose.swing;
    let sway = [(pose.age * 0.09).cos() * 0.05 + 0.05, (pose.age * 0.067).sin() * 0.05];
    let person = model.iter().any(|p| p.moves == Moves::Body);
    let pi = core::f32::consts::PI;
    // HumanoidModel.setupAttackAnimation.
    let (blow, twist) = (pose.blow, (pose.blow.sqrt() * 2.0 * pi).sin() * 0.2);
    places.clear();
    for part in model {
        let p = &part.pose;
        let (mut at, mut turn) = ([p[0], p[1], p[2]], [p[3], p[4], p[5]]);
        let bent = pose.sneaking && person;
        let holding = |side: usize, turn: &mut [f32; 3]| {
            if pose.holds[side] {
                turn[0] = turn[0] * 0.5 - pi / 10.0;
            }
            let out = if side == 0 { 1.0 } else { -1.0 };
            turn[2] += sway[0] * out;
            turn[0] += sway[1] * out;
        };
        match part.moves {
            Moves::Still | Moves::Plate => {}
            Moves::Head => {
                turn[0] += pose.head[0];
                turn[1] += pose.head[1];
                at[1] += if bent { 4.2 } else { 0.0 };
            }
            Moves::Leg => turn[0] += leg,
            Moves::LegOpposite => turn[0] -= leg,
            Moves::Arm => {
                turn[0] -= leg / 1.4;
                if person {
                    holding(0, &mut turn);
                }
                if blow > 0.0 {
                    let f = 1.0 - (1.0 - blow).powi(4);
                    let (a, b) = ((f * pi).sin(), (blow * pi).sin() * -(pose.head[0] - 0.7) * 0.75);
                    turn[0] -= a * 1.2 + b;
                    turn[1] += twist * 2.0;
                    turn[2] += (blow * pi).sin() * -0.4;
                }
            }
            Moves::ArmOpposite => {
                turn[0] += leg / 1.4;
                if person {
                    holding(1, &mut turn);
                }
            }
            Moves::ArmForward => turn[0] = -pi / 2.0 - (blow * pi).sin() * 1.2,
            Moves::Body => {
                turn[1] += twist;
                if bent {
                    turn[0] = 0.5;
                    at[1] += 3.2;
                }
            }
        }
        if pose.riding && person {
            // HumanoidModel: sitting.
            match part.moves {
                Moves::Leg => turn = [-1.413_716_7, pi / 10.0, 0.078_539_82],
                Moves::LegOpposite => turn = [-1.413_716_7, -pi / 10.0, -0.078_539_82],
                Moves::Arm | Moves::ArmOpposite => turn[0] -= pi / 5.0,
                _ => {}
            }
        }
        let mut size = [p[6], p[7], p[8]];
        if let Some((parts, flags, way)) = &pose.stand {
            let n = match part.moves {
                Moves::Head => Some(0),
                Moves::Body => Some(1),
                Moves::ArmOpposite => Some(2),
                Moves::Arm => Some(3),
                Moves::LegOpposite => Some(4),
                Moves::Leg => Some(5),
                Moves::Still | Moves::ArmForward | Moves::Plate => None,
            };
            if part.moves == Moves::Plate {
                turn[1] = -way.to_radians();
            }
            let hidden = match part.moves {
                Moves::Arm | Moves::ArmOpposite => flags & 4 == 0,
                Moves::Plate => flags & 8 != 0,
                _ => false,
            };
            if hidden {
                size = [0.0; 3];
                at = [0.0; 3];
            }
            if let Some(n) = n {
                turn = parts[n].map(f32::to_radians);
            }
        }
        if bent {
            match part.moves {
                Moves::Leg | Moves::LegOpposite => {
                    at[2] += 4.0;
                    at[1] += 0.2;
                }
                Moves::Arm | Moves::ArmOpposite => {
                    turn[0] += 0.4;
                    at[1] += 3.2;
                }
                _ => {}
            }
        }
        let own = Place::pose(at, turn, size);
        let place = part.parent.and_then(|i| places.get(i as usize)).unwrap_or(&pose.root).mul(&own);
        places.push(place);
    }
}

/// The round shadow under something, on the solid blocks up to two below it.
fn shadow(p: [f32; 3], radius: f32, scene: &Scene, draw: &mut Draw) {
    let Some(s) = scene.atlas.sprites.get("misc/shadow") else { return };
    let [u, v, w, h] = s.at.map(f32::from);
    draw.phase(Phase::World);
    for z in (p[2] - radius).floor() as i32..=(p[2] + radius).floor() as i32 {
        for x in (p[0] - radius).floor() as i32..=(p[0] + radius).floor() as i32 {
            for y in ((p[1] - 2.0).floor() as i32..=(p[1] - 0.01).floor() as i32).rev() {
                let Some(state) = scene.world.state(x, y, z) else { break };
                if !matches!(scene.models.look(state).kind, Kind::Solid | Kind::Cube) {
                    continue;
                }
                let top = (y + 1) as f32;
                let light = scene.world.light_at(x, y + 1, z).map_or(15, |l| l.0.max(l.1));
                let dark = ((1.0 - (p[1] - top) * 0.5) * 0.5 * (0.3 + f32::from(light) / 15.0 * 0.7)).clamp(0.0, 1.0);
                let (x0, x1) = ((x as f32).max(p[0] - radius), ((x + 1) as f32).min(p[0] + radius));
                let (z0, z1) = ((z as f32).max(p[2] - radius), ((z + 1) as f32).min(p[2] + radius));
                let at = |x: f32, z: f32| {
                    let (a, b) = ((x - p[0] + radius) / (2.0 * radius), (z - p[2] + radius) / (2.0 * radius));
                    Vertex::of([x, top + 0.01, z], u + a * w, v + b * h, [255, 255, 255, (dark * 255.0) as u8])
                };
                draw.quad(Img::Atlas, Mode::Blend, [at(x0, z0), at(x0, z1), at(x1, z1), at(x1, z0)]);
                break;
            }
        }
    }
}

/// ExperienceOrbRenderer.
fn orb(e: &Entity, p: [f32; 3], scene: &Scene, draw: &mut Draw) {
    let Some(s) = scene.atlas.sprites.get("misc/orb") else { return };
    let value = if e.number > 0 { e.number } else { e.data };
    let icon = [2477, 1237, 617, 307, 149, 73, 37, 17, 7, 3].iter().position(|v| value >= *v).map_or(0, |i| 10 - i);
    let (u, v) = (f32::from(s.at[0]) + (icon % 4 * 16) as f32, f32::from(s.at[1]) + (icon / 4 * 16) as f32);
    let t = e.born.elapsed().as_secs_f32() * 10.0;
    let c = [((t.sin() + 1.0) * 0.5 * 255.0) as u8, 255, (((t + 4.188_79).sin() + 1.0) * 0.1 * 255.0) as u8, 128];
    let (right, up) = facing(p, scene.air.eye);
    let at = |a: f32, b: f32, s: f32, t: f32| Vertex::of(std::array::from_fn(|i| p[i] + right[i] * a * 0.3 + up[i] * (b * 0.3) + if i == 1 { 0.1 } else { 0.0 }), u + s, v + t, c);
    draw.quad(Img::Atlas, Mode::Blend, [at(-0.5, -0.25, 0.0, 16.0), at(0.5, -0.25, 16.0, 16.0), at(0.5, 0.75, 16.0, 0.0), at(-0.5, 0.75, 0.0, 0.0)]);
}

/// Flames round something that burns (FlameFeatureRenderer), facing the eye.
fn fire(p: [f32; 3], ty: &EntityType, scene: &Scene, draw: &mut Draw) {
    let w = ty.width * 1.4;
    let (right, _) = facing([p[0], scene.air.eye[1], p[2]], scene.air.eye);
    let layer = scene.models.fire[0];
    let m = scene.models.moving[layer as usize] as usize;
    let layer = layer.wrapping_add(scene.moving.get(m).map_or(0, |m| *m as i16 as u16));
    let (mut y, mut half) = (p[1], w * 0.5);
    let mut flip = false;
    while y < p[1] + ty.height {
        let at = |a: f32, b: f32, u: f32, v: f32| Vertex::block([p[0] + right[0] * a, y + b, p[2] + right[2] * a], if flip { 16.0 - u } else { u }, v, layer, [255; 4]);
        draw.quad(Img::Blocks, Mode::Solid, [at(-half, 0.0, 0.0, 16.0), at(half, 0.0, 16.0, 16.0), at(half, w, 16.0, 0.0), at(-half, w, 0.0, 0.0)]);
        y += w * 0.45;
        half *= 0.9;
        flip = !flip;
    }
}

/// Right and up for something at `p` that always faces the eye.
pub fn facing(p: [f32; 3], eye: [f32; 3]) -> ([f32; 3], [f32; 3]) {
    let f: [f32; 3] = std::array::from_fn(|i| eye[i] - p[i]);
    let flat = (f[0] * f[0] + f[2] * f[2]).sqrt().max(1.0e-4);
    let right = [f[2] / flat, 0.0, -f[0] / flat];
    let n = (flat * flat + f[1] * f[1]).sqrt();
    let up = crate::math::cross(f.map(|v| v / n), right);
    (right, up)
}
