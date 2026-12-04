use crate::prelude::*;

pub const EAT: usize = 0;
pub const STAND: usize = 1;
pub const MOUTH: usize = 2;
/// `AbstractHorse.tailCounter`: client-side, it only drives the model.
pub const TAIL: usize = 3;
/// How long a client counts a rear the server's flags say is on. A client
/// never runs `standCounter` (`standIfPossible` only sets it on the server);
/// `isStanding` is just the synched flag. The mount a client drives does run
/// `stand_tick`, so a counter of 1 would end the rear a tick after the flag
/// arrived, long before the jump lands. The next flags without the bit end it.
const CLIENT_STANDING: i32 = 1 << 20;
/// `AbstractHorse.aiStep`'s `moveTail` (one in 200 ticks) and the counter's
/// step in `tick` (it runs to 8, then stops). A client runs it on its own
/// random, as vanilla's client-side `aiStep` does.
pub fn tail_tick(m: &mut Mob) {
    if m.random.below(200) == 0 {
        m.anim.v[TAIL] = 1.0;
    }
    if m.anim.v[TAIL] > 0.0 {
        m.anim.v[TAIL] += 1.0;
        if m.anim.v[TAIL] > 8.0 {
            m.anim.v[TAIL] = 0.0;
        }
    }
}

/// `AbstractHorse.tick`'s eat, stand and mouth animations, which follow the
/// eating and standing flags (`flag` and `counter > 0`), and the end of
/// `allowStandSliding` once it stands no more.
pub fn animate(m: &mut Mob) {
    let (eating, standing) = (m.extra.flag, m.extra.counter > 0);
    let v = &mut m.anim.v;
    if standing {
        v[EAT] = 0.0;
        m.anim.vo[EAT] = 0.0;
        v[STAND] = (v[STAND] + (1.0 - v[STAND]) * 0.4 + 0.05).min(1.0);
    } else {
        if eating {
            v[EAT] = (v[EAT] + (1.0 - v[EAT]) * 0.4 + 0.05).min(1.0);
        } else {
            v[EAT] = (v[EAT] - v[EAT] * 0.4 - 0.05).max(0.0);
        }
        let s = v[STAND];
        v[STAND] = (s + (0.8 * s * s * s - s) * 0.6 - 0.05).max(0.0);
    }
    v[MOUTH] = (v[MOUTH] - v[MOUTH] * 0.7 - 0.05).max(0.0);
}

/// `AbstractHorse.tick` on a client that is not the server: the animations
/// follow the flags of the synched data (`set_flags`).
pub fn client_tick(m: &mut Mob) {
    m.anim.vo = m.anim.v;
    animate(m);
    tail_tick(m);
}

/// `AbstractHorse.DATA_ID_FLAGS` on a client: eating 16 and standing 32.
pub fn set_flags(m: &mut Mob, flags: u8) {
    m.extra.flag = flags & 16 != 0;
    if flags & 32 == 0 {
        m.extra.counter = 0;
    } else if m.extra.counter == 0 {
        m.extra.counter = CLIENT_STANDING;
    }
}

/// `AbstractEquineModel.setupAnim` with the adult and baby offsets.
pub fn anim(m: &Mob, s: &State, p: &mut Poses) {
    let baby = m.is_baby();
    let donkey = matches!(m.species(), Species::Donkey | Species::Mule);
    // Leg/tail/head parameters (getLeg*, getTailXRotOffset).
    let (stand_angle, stand_y, stand_z, stand_x_off, tail_off) = match (baby, donkey) {
        (false, _) => (PI / 12.0, 12.0, 4.0, -PI / 3.0, 0.0),
        (true, false) => (PI / 12.0, 4.0, 0.0, -PI / 3.0, -PI / 2.0),
        (true, true) => (PI / 3.0, 1.0, 0.5, 0.0, -PI / 4.0),
    };
    let clamped = s.y_rot.clamp(-20.0, 20.0);
    let mut head_x = s.x_rot.to_radians();
    let (speed, pos) = (s.speed, s.pos);
    if speed > 0.2 {
        head_x += (pos * 0.8).mcos() * 0.15 * speed;
    }
    let eating = m.anim.lerp(EAT, s.partial);
    let standing = m.anim.lerp(STAND, s.partial);
    let istand = 1.0 - standing;
    let feeding = m.anim.lerp(MOUTH, s.partial);
    let in_water = if m.in_water { 0.2 } else { 1.0 };
    let leg1 = (in_water * pos * 0.6662 + PI).mcos();
    let leg_x = leg1 * 0.8 * speed;
    let base = (1.0 - standing.max(eating)) * (PI / 6.0 + head_x + feeding * s.age.msin() * 0.05);
    p.xrot(
        "head_parts",
        standing * (PI / 12.0 + head_x) + eating * (2.181_661_6 + s.age.msin() * 0.05) + base,
    );
    p.yrot(
        "head_parts",
        standing * clamped.to_radians() + (1.0 - standing.max(eating)) * clamped.to_radians(),
    );
    // animateHeadPartsPlacement
    {
        let hp = p.get("head_parts");
        let lerp = |t: f32, a: f32, b: f32| a + (b - a) * t;
        if baby && donkey {
            hp[1] = lerp(eating, hp[1], -1.2);
            hp[2] = lerp(standing, hp[2], -3.6);
        } else if baby {
            hp[1] += lerp(eating, lerp(standing, 0.0, -2.0), 2.0);
            hp[2] = lerp(standing, hp[2], -4.0);
        } else {
            hp[1] += lerp(eating, lerp(standing, 0.0, -8.0), 7.0);
            hp[2] = lerp(standing, hp[2], -4.0);
        }
    }
    let body_x = p.get("body")[3];
    p.xrot("body", standing * (-PI / 4.0) + istand * body_x);
    {
        let lf = p.get("left_front_leg");
        lf[1] -= stand_y * standing;
        lf[2] += stand_z * standing;
        let (y, z) = (lf[1], lf[2]);
        let rf = p.get("right_front_leg");
        rf[1] = y;
        rf[2] = z;
    }
    let stand = stand_angle * standing;
    let bob = (s.age * 0.6 + PI).mcos();
    let rleg = (stand_x_off + bob) * standing + leg_x * istand;
    let lleg = (stand_x_off - bob) * standing - leg_x * istand;
    p.xrot("left_hind_leg", stand - leg1 * 0.5 * speed * istand);
    p.xrot("right_hind_leg", stand + leg1 * 0.5 * speed * istand);
    p.xrot("left_front_leg", rleg);
    p.xrot("right_front_leg", lleg);
    if baby && donkey {
        let lerp = |t: f32, a: f32, b: f32| a + (b - a) * t;
        // BabyDonkeyModel lerps the right leg from the left leg's new height.
        let y = lerp(standing, p.get("left_hind_leg")[1], -0.3);
        p.get("left_hind_leg")[1] = y;
        p.get("right_hind_leg")[1] = lerp(standing, y, -0.3);
    }
    let age = if baby { 0.5 } else { 1.0 };
    p.xrot("tail", tail_off + PI / 6.0 + speed * 0.75);
    {
        let t = p.get("tail");
        t[1] += speed * age;
        t[2] += speed * 2.0 * age;
    }
    // animateTail: the tail swings while the counter runs.
    p.yrot(
        "tail",
        if m.anim.v[TAIL] > 0.0 {
            (s.age * 0.7).mcos()
        } else {
            0.0
        },
    );
    if baby && donkey {
        // BabyDonkeyModel overrides the state's pitch with -30 degrees and
        // sets the head parts again.
        let head_x = -30.0f32 * (PI / 180.0);
        let base =
            (1.0 - standing.max(eating)) * (PI / 6.0 + head_x + feeding * s.age.msin() * 0.05);
        p.xrot(
            "head_parts",
            standing * (PI / 12.0 + head_x) + eating * (PI / 2.0 + s.age.msin() * 0.05) + base,
        );
    }
}

/// Whether `ai_step` above runs this species' grazing and rearing, so that
/// the server's flags 16 and 32 mean eating and standing.
pub fn grazes(s: Species) -> bool {
    is_equine(s) && !super::camel::is_camel(s) && !is_llama(s)
}


pub fn is_llama(s: Species) -> bool {
    matches!(s, Species::Llama | Species::TraderLlama)
}
pub fn is_equine(s: Species) -> bool {
    use Species as S;
    is_llama(s) || super::camel::is_camel(s) || matches!(s, S::Horse | S::Donkey | S::Mule | S::SkeletonHorse | S::ZombieHorse)
}

/// `AbstractHorse.getPassengerAttachmentPoint`: a horse up on its hind legs slides its rider back and up.
pub fn rear_offset(m: &Mob) -> [f64; 3] {
    if !grazes(m.species()) || is_llama(m.species()) {
        return [0.0; 3];
    }
    let stand = f64::from(m.anim.vo[STAND]) * if m.is_baby() { 0.5 } else { 1.0 };
    [0.0, 0.15 * stand, -0.7 * stand]
}
