use crate::prelude::*;

const ROLLING: i8 = 2;
const STUNG: i8 = 4;
const NECTAR: i8 = 8;

#[derive(Clone, Copy, Debug, Default)]
pub struct Bee {
    /// `DATA_FLAGS_ID`
    pub flags: i8,
    /// `DATA_ANGER_END_TIME`, 0 or below when calm.
    pub anger_end: i64,
    pub roll: f32,
    pub roll_o: f32,
}

pub fn rolling(m: &Mob) -> bool {
    m.extra.bee.flags & ROLLING != 0
}
pub fn has_stung(m: &Mob) -> bool {
    m.extra.bee.flags & STUNG != 0
}
pub fn has_nectar(m: &Mob) -> bool {
    m.extra.bee.flags & NECTAR != 0
}
pub fn angry(m: &Mob) -> bool {
    m.extra.bee.anger_end > 0
}

/// `Bee.tick`: the roll.
pub fn client_tick(m: &mut Mob) {
    let roll = rolling(m);
    let b = &mut m.extra.bee;
    b.roll_o = b.roll;
    b.roll = if roll { (b.roll + 0.2).min(1.0) } else { (b.roll - 0.24).max(0.0) };
}
