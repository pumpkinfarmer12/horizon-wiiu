//! What the player rides and steers itself: boats (AbstractBoat) and mounts with a saddle
//! (AbstractHorse and its kin). The server takes the rider's word for where they are, within reason.

use crate::pack::{Blocks, Models};
use crate::player::{Input, Player};
use crate::world::World;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Boat,
    Mount,
}

pub struct Vehicle {
    pub id: i32,
    pub kind: Kind,
    /// Where it is, how it moves and which way it looks; its size too.
    pub body: Player,
    /// A boat's turning, in degrees a tick.
    pub spin: f32,
    pub paddles: [bool; 2],
    /// Ticks the jump button has been held, and how hard that makes the jump.
    charging: u32,
    pub charge: f32,
    /// A jump let go: how hard.
    pub leaps: Option<f32>,
    /// Its own jump strength.
    pub jump: f64,
    /// How far above its place the rider's feet are.
    pub seat: f64,
}

impl Vehicle {
    pub fn new(id: i32, kind: Kind, pos: [f64; 3], yaw: f32, width: f32, height: f32, seat: f64) -> Vehicle {
        let mut body = Player::new(pos);
        (body.yaw, body.width, body.height) = (yaw, f64::from(width), f64::from(height));
        body.step = if kind == Kind::Boat { 0.0 } else { 1.0 };
        body.walk_speed = 0.225;
        Vehicle { id, kind, body, spin: 0.0, paddles: [false; 2], charging: 0, charge: 0.0, leaps: None, jump: 0.7, seat }
    }

    /// Where the rider's feet are.
    pub fn rider(&self) -> [f64; 3] {
        let p = self.body.pos;
        [p[0], p[1] + self.seat, p[2]]
    }

    /// One tick. `yaw` and `pitch` are the rider's.
    pub fn tick(&mut self, input: Input, yaw: f32, world: &World, blocks: &Blocks, models: &Models) {
        match self.kind {
            Kind::Boat => self.boat(input, world, blocks, models),
            Kind::Mount => self.mount(input, yaw, world, blocks, models),
        }
    }

    /// AbstractBoat.floatBoat, controlBoat and move.
    fn boat(&mut self, input: Input, world: &World, blocks: &Blocks, models: &Models) {
        let b = &mut self.body;
        b.previous = b.pos;
        let bb = b.bounds();
        let cells = |lo: [f64; 3], hi: [f64; 3]| {
            let (lo, hi) = (lo.map(|v| v.floor() as i32), hi.map(|v| v.ceil() as i32));
            (lo[0]..hi[0]).flat_map(move |x| (lo[1]..hi[1]).flat_map(move |y| (lo[2]..hi[2]).map(move |z| [x, y, z])))
        };
        // How high the water is round its bottom.
        let mut level = f64::MIN;
        for [x, y, z] in cells(bb.min, [bb.max[0], bb.min[1] + 0.001, bb.max[2]]) {
            let f = world.state(x, y, z).map(|s| models.look(s).fluid).unwrap_or_default();
            if f.is_water() {
                let above = world.state(x, y + 1, z).map(|s| models.look(s).fluid).unwrap_or_default();
                let h = if above.is_water() { 1.0 } else { f64::from(f.height()) };
                level = level.max(f64::from(y) + h);
            }
        }
        let (mut slow, mut lift) = (0.9, 0.0);
        if level > bb.min[1] {
            lift = (level - bb.min[1]) / b.height;
        } else {
            // The ground under it: ice lets it slide.
            let (mut sum, mut n) = (0.0, 0);
            for [x, y, z] in cells([bb.min[0], bb.min[1] - 0.001, bb.min[2]], [bb.max[0], bb.min[1], bb.max[2]]) {
                if let Some(s) = world.state(x, y, z).filter(|s| *s != 0 && !blocks.collision(*s).is_empty()) {
                    sum += f64::from(blocks.get(s).friction);
                    n += 1;
                }
            }
            if n > 0 {
                slow = sum / f64::from(n) / 2.0;
            }
        }
        b.vel = [b.vel[0] * slow, b.vel[1] - 0.04, b.vel[2] * slow];
        self.spin *= slow as f32;
        if lift > 0.0 {
            b.vel[1] = (b.vel[1] + lift * (0.04 / 0.65)) * 0.75;
        }
        let (left, right, up, down) = (input.strafe > 0.3, input.strafe < -0.3, input.forward > 0.3, input.forward < -0.3);
        self.spin += f32::from(i8::from(right) - i8::from(left));
        let mut push = 0.0;
        if left != right && !up && !down {
            push += 0.005;
        }
        b.yaw += self.spin;
        if up {
            push += 0.04;
        }
        if down {
            push -= 0.005;
        }
        let (s, c) = f64::from(-b.yaw).to_radians().sin_cos();
        b.vel[0] += s * push;
        b.vel[2] += c * push;
        self.paddles = [right && !left || up, left && !right || up];
        let v = b.vel;
        b.move_by(v, world, blocks);
    }

    /// AbstractHorse.tickRidden, getRiddenInput and executeRidersJump.
    fn mount(&mut self, input: Input, yaw: f32, world: &World, blocks: &Blocks, models: &Models) {
        let b = &mut self.body;
        b.yaw = yaw;
        if input.jump {
            self.charging += 1;
            self.charge = if self.charging < 10 { self.charging as f32 * 0.1 } else { 0.8 + 2.0 / (self.charging - 9) as f32 * 0.1 };
        } else if self.charging > 0 {
            self.charging = 0;
            let power = std::mem::take(&mut self.charge);
            if b.on_ground {
                let power = if power >= 0.9 { 1.0 } else { 0.4 + 0.4 * power / 0.9 };
                b.vel[1] = self.jump * f64::from(power);
                if input.forward > 0.0 {
                    let (s, c) = f64::from(b.yaw).to_radians().sin_cos();
                    b.vel[0] -= 0.4 * s * f64::from(power);
                    b.vel[2] += 0.4 * c * f64::from(power);
                }
                self.leaps = Some(power);
            }
        }
        let forward = if input.forward <= 0.0 { input.forward * 0.25 } else { input.forward };
        b.tick(Input { forward, strafe: input.strafe * 0.5, ..Input::default() }, world, blocks, models);
    }
}
