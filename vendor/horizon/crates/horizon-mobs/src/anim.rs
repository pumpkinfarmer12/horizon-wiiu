//! `EntityModel.setupAnim` by family: quadrupeds, humanoids, creepers, spiders, chickens...
use crate::prelude::*;

/// The LivingEntityRenderState values setupAnim reads.
#[derive(Clone, Copy, Debug)]
pub struct State {
    pub pos: f32,
    pub speed: f32,
    pub age: f32,
    /// Head yaw relative to the body, degrees.
    pub y_rot: f32,
    /// Head pitch, degrees.
    pub x_rot: f32,
    pub swing: f32,
    pub baby: bool,
    pub partial: f32,
}

/// `WalkAnimationState.position(partial)`: babies' legs move 3 times as far.
pub fn walk_position(m: &Mob, alpha: f32) -> f32 {
    (m.limb_position - m.limb_speed * (1.0 - alpha)) * if m.is_baby() { 3.0 } else { 1.0 }
}

/// `LivingEntityRenderer.extractRenderState`'s `bodyRot` (`solveBodyRot`):
/// the rider of a living vehicle is drawn from the vehicle's body and its own
/// head, any other mob from its own body.
pub fn body_rot(m: &Mob, alpha: f32) -> f32 {
    match m.extra.vehicle_body {
        Some((before, now)) => {
            let head = m.previous_head_yaw + wrap(m.head_yaw - m.previous_head_yaw) * alpha;
            solve_body_rot(head, before + wrap(now - before) * alpha)
        }
        None => m.previous_body_yaw + wrap(m.body_yaw - m.previous_body_yaw) * alpha,
    }
}

/// A rider's body: its vehicle's, as far as its head can turn from there.
fn solve_body_rot(head: f32, vehicle: f32) -> f32 {
    let off = wrap(head - vehicle).clamp(-85.0, 85.0);
    let body = head - off;
    if off.abs() > 50.0 { body + off * 0.2 } else { body }
}

pub fn state(m: &Mob, alpha: f32) -> State {
    let body = body_rot(m, alpha);
    let head = m.previous_head_yaw + wrap(m.head_yaw - m.previous_head_yaw) * alpha;
    let mut swing = m.anim.attack_anim - m.anim.attack_anim_o;
    if swing < 0.0 {
        swing += 1.0;
    }
    let swing = m.anim.attack_anim_o + swing * alpha;
    // LivingEntityRenderer.extractRenderState: riding motion is not walking.
    let walking = m.alive() && !m.extra.passenger;
    State {
        pos: if walking {
            walk_position(m, alpha)
        } else {
            0.0
        },
        speed: if walking {
            (m.previous_limb_speed + (m.limb_speed - m.previous_limb_speed) * alpha).min(1.0)
        } else {
            0.0
        },
        age: m.age as f32 + alpha,
        y_rot: wrap(head - body),
        x_rot: m.previous_head_pitch + (m.head_pitch - m.previous_head_pitch) * alpha,
        swing,
        baby: m.is_baby(),
        partial: alpha,
    }
}

fn head(p: &mut Poses, s: &State) {
    p.xrot("head", s.x_rot.to_radians());
    p.yrot("head", s.y_rot.to_radians());
}

/// QuadrupedModel.setupAnim
pub fn quadruped(p: &mut Poses, s: &State) {
    head(p, s);
    let (pos, sp) = (s.pos, s.speed);
    p.xrot("right_hind_leg", (pos * 0.6662).mcos() * 1.4 * sp);
    p.xrot("left_hind_leg", (pos * 0.6662 + PI).mcos() * 1.4 * sp);
    p.xrot("right_front_leg", (pos * 0.6662 + PI).mcos() * 1.4 * sp);
    p.xrot("left_front_leg", (pos * 0.6662).mcos() * 1.4 * sp);
}

/// AnimationUtils.bobModelPart
fn bob(p: &mut Poses, n: &str, age: f32, scale: f32) {
    let q = p.get(n);
    q[5] += scale * ((age * 0.09).mcos() * 0.05 + 0.05);
    q[3] += scale * ((age * 0.067).msin() * 0.05);
}

/// Select the main/off-hand poses without dispatching hooks or allocating.
pub fn humanoid_arm_poses(m: &Mob, swing: f32) -> [ArmPose; 2] {
    let player = matches!(m.kind, Anim::Humanoid { zombie_arms: false });
    if !player {
        let default = if m.kind == Anim::Skeleton
            && m.extra.main_hand_id() == Some("minecraft:bow")
            && m.aggressive
        {
            ArmPose::Bow
        } else if m.kind == Anim::Drowned
            && m.aggressive
            && m.extra.main_hand_id() == Some("minecraft:trident")
        {
            ArmPose::ThrowTrident
        } else if m.kind != Anim::Skeleton
            && m.extra
                .main_hand_id()
                .and_then(crate::spear::Kinetic::of)
                .is_some()
        {
            ArmPose::Spear
        } else {
            ArmPose::Empty
        };
        let main = default;
        return [main, ArmPose::Empty];
    }
    let using_main = m.extra.using_item > 0 && !m.extra.using_off_hand;
    let using_off = m.extra.using_item > 0 && m.extra.using_off_hand;
    // AvatarRenderer.getArmPose: an arm holding a spear (at rest too).
    let spear_in = |hand: Option<&str>| hand.and_then(crate::spear::Kinetic::of);
    let (main_spear, off_spear) = (
        spear_in(m.extra.main_hand_id()),
        spear_in(m.extra.off_hand_id()),
    );
    // AvatarRenderer.getArmPose: a loaded crossbow is held up, an item in
    // use poses its arm by its use animation, a spear is held out.
    let hand_pose = |held: Option<&str>, using: bool, spear: bool| match held {
        None => ArmPose::Empty,
        Some("minecraft:crossbow") if m.extra.charged && swing == 0.0 => {
            ArmPose::CrossbowHold
        }
        Some(item) => match using.then(|| crate::mob::use_animation(item)) {
            Some(UseAnimation::Block) => ArmPose::Block,
            Some(UseAnimation::Bow) => ArmPose::Bow,
            Some(UseAnimation::Trident) => ArmPose::ThrowTrident,
            Some(UseAnimation::Crossbow) => ArmPose::CrossbowCharge,
            Some(UseAnimation::Spyglass) => ArmPose::Spyglass,
            Some(UseAnimation::TootHorn) => ArmPose::TootHorn,
            Some(UseAnimation::Brush) => ArmPose::Brush,
            Some(UseAnimation::Spear) => ArmPose::Spear,
            _ if spear => ArmPose::Spear,
            _ => ArmPose::Item,
        },
    };
    let pose = hand_pose(
        m.extra.main_hand_id(),
        using_main,
        main_spear.is_some(),
    );
    let off = if !pose.affects_offhand() {
        hand_pose(
            m.extra.off_hand_id(),
            using_off,
            off_spear.is_some(),
        )
    } else {
        ArmPose::Empty
    };
    [pose, off]
}

/// HumanoidModel.setupAnim with empty hands (endermen).
/// Passes `isPassenger` so a seated enderman keeps the humanoid riding pose
/// (vanilla EndermanModel.setupAnim calls super first, then halves/clamps xRot).
pub fn humanoid_pub(p: &mut Poses, s: &State, m: &Mob) {
    let mut h = Hum::new(ArmPose::Empty, ArmPose::Empty);
    h.passenger = m.extra.passenger;
    humanoid(p, s, &h);
}

/// `AnimationUtils.swingWeaponDown`: the main arm swings down, the other
/// one hangs and bobs.
pub fn swing_weapon_down(p: &mut Poses, swing: f32, age: f32, left_main: bool) {
    let attack2 = (swing * PI).msin();
    let attack = ((1.0 - (1.0 - swing) * (1.0 - swing)) * PI).msin();
    let (main, off) = if left_main {
        ("left_arm", "right_arm")
    } else {
        ("right_arm", "left_arm")
    };
    p.zrot("right_arm", 0.0);
    p.zrot("left_arm", 0.0);
    p.yrot("right_arm", PI / 20.0);
    p.yrot("left_arm", -PI / 20.0);
    p.xrot(main, -1.884_955_8 + (age * 0.09).mcos() * 0.15);
    p.xrot(off, -0.0 + (age * 0.19).mcos() * 0.5);
    p.get(main)[3] += attack2 * 2.2 - attack * 0.4;
    p.get(off)[3] += attack2 * 1.2 - attack * 0.4;
    bob(p, "right_arm", age, 1.0);
    bob(p, "left_arm", age, -1.0);
}

/// What `HumanoidModel.setupAnim` reads besides the walk and head inputs.
#[derive(Clone, Copy, Debug)]
pub struct Hum {
    pub right: ArmPose,
    pub left: ArmPose,
    pub crouching: bool,
    pub passenger: bool,
    pub fall_flying: bool,
    pub fly_speed_scale: f32,
    /// `Some(aggressive)` for `ZombieModel`-style `animateZombieArms`.
    pub zombie: Option<bool>,
    /// The main hand holds something (`getMainHandItemStack() != EMPTY`).
    pub holding: bool,
    /// `maxCrossbowChargeDuration`, `ticksUsingItem`.
    pub charge: (f32, f32),
    /// `PiglinModel.setupAttackAnimation`: swing a held weapon down.
    pub weapon_swing: bool,
    /// `swimAmount` at this frame.
    pub swim: f32,
    /// `isUsingItem`: the swim stroke leaves the arms alone.
    pub using_item: bool,
    /// The arm the current swing moves (`Some(true)` for the right one).
    pub swing_right_arm: Option<bool>,
    /// The swing is a STAB (`SwingAnimationType` 2): a spear's jab.
    pub stab: bool,
    /// `mainArm` is the left one (`Mob.isLeftHanded`): a mob's swing uses it.
    pub left_main: bool,
    /// The spear each arm (right, left) holds, and how long that arm has
    /// been using it (`ticksUsingItem(arm)`, 0 when it is not).
    pub spear: [Option<crate::spear::Kinetic>; 2],
    pub spear_ticks: [f32; 2],
}

impl Hum {
    pub fn new(right: ArmPose, left: ArmPose) -> Self {
        Self {
            right,
            left,
            crouching: false,
            passenger: false,
            fall_flying: false,
            fly_speed_scale: 1.0,
            zombie: None,
            holding: false,
            charge: (0.0, 0.0),
            weapon_swing: false,
            swim: 0.0,
            using_item: false,
            swing_right_arm: None,
            stab: false,
            left_main: false,
            spear: [None; 2],
            spear_ticks: [0.0; 2],
        }
    }
}

/// Kinetic data belongs to the physical arm holding the item, including a mob's off hand.
pub fn humanoid_spears(m: &Mob, h: &mut Hum, partial: f32) {
    let main_side = usize::from(m.main_arm_left());
    h.spear[main_side] = m.extra.main_hand_id().and_then(crate::spear::Kinetic::of);
    h.spear[1 - main_side] = m.extra.off_hand_id().and_then(crate::spear::Kinetic::of);
    if m.extra.using_item > 0 {
        let using_side = if m.extra.using_off_hand {
            1 - main_side
        } else {
            main_side
        };
        h.spear_ticks[using_side] = m.extra.using_item as f32 + partial;
    }
}

/// `AnimationUtils.animateCrossbowHold`.
pub fn crossbow_hold(p: &mut Poses, hx: f32, hy: f32, in_right: bool) {
    let (hold, shoot) = if in_right {
        ("right_arm", "left_arm")
    } else {
        ("left_arm", "right_arm")
    };
    p.yrot(hold, if in_right { -0.3 } else { 0.3 } + hy);
    p.yrot(shoot, if in_right { 0.6 } else { -0.6 } + hy);
    p.xrot(hold, -PI / 2.0 + hx + 0.1);
    p.xrot(shoot, -1.5 + hx);
}

/// `AnimationUtils.animateCrossbowCharge`.
pub fn crossbow_charge(p: &mut Poses, max: f32, ticks: f32, in_right: bool) {
    let (hold, pull) = if in_right {
        ("right_arm", "left_arm")
    } else {
        ("left_arm", "right_arm")
    };
    p.yrot(hold, if in_right { -0.8 } else { 0.8 });
    p.xrot(hold, -0.970_796_35);
    p.xrot(pull, -0.970_796_35);
    let use_ticks = ticks.clamp(0.0, max);
    let alpha = use_ticks / max;
    let lerp = |a: f32, p0: f32, p1: f32| p0 + a * (p1 - p0);
    p.yrot(
        pull,
        lerp(alpha, 0.4, 0.85) * if in_right { 1.0 } else { -1.0 },
    );
    let x = lerp(alpha, p.get(pull)[3], -PI / 2.0);
    p.xrot(pull, x);
}

/// `HumanoidModel.SPYGLASS_ARM_ROT_X`.
const SPYGLASS_ARM_ROT_X: f32 = 1.919_862_2;

fn pose_arm(p: &mut Poses, pose: ArmPose, right: bool, h: &Hum) {
    let arm = if right { "right_arm" } else { "left_arm" };
    let (hx, hy) = (p.get("head")[3], p.get("head")[4]);
    match pose {
        ArmPose::Empty => p.yrot(arm, 0.0),
        ArmPose::Item => {
            let x = p.get(arm)[3];
            p.xrot(arm, x * 0.5 - PI / 10.0);
            p.yrot(arm, 0.0);
        }
        // Vanilla's BRUSH case: the ITEM pose with twice the drop.
        ArmPose::Brush => {
            let x = p.get(arm)[3];
            p.xrot(arm, x * 0.5 - PI / 5.0);
            p.yrot(arm, 0.0);
        }
        ArmPose::Block => {
            let x = p.get(arm)[3] * 0.5 - 0.942_477_9 + hx.clamp(-1.396_263_4, 0.436_332_32);
            p.xrot(arm, x);
            p.yrot(
                arm,
                if right { -FRAC_PI_6 } else { FRAC_PI_6 } + hy.clamp(-FRAC_PI_6, FRAC_PI_6),
            );
        }
        ArmPose::Bow => {
            p.yrot("right_arm", -0.1 + hy - if right { 0.0 } else { 0.4 });
            p.yrot("left_arm", 0.1 + hy + if right { 0.4 } else { 0.0 });
            p.xrot("right_arm", -PI / 2.0 + hx);
            p.xrot("left_arm", -PI / 2.0 + hx);
        }
        ArmPose::ThrowTrident => {
            let x = p.get(arm)[3];
            p.xrot(arm, x * 0.5 - PI);
            p.yrot(arm, 0.0);
        }
        ArmPose::Spyglass => {
            let crouch = if h.crouching { 0.261_799_4 } else { 0.0 };
            p.xrot(arm, (hx - SPYGLASS_ARM_ROT_X - crouch).clamp(-2.4, 3.3));
            p.yrot(arm, hy + if right { -0.261_799_4 } else { 0.261_799_4 });
        }
        ArmPose::TootHorn => {
            p.xrot(arm, hx.clamp(-1.2, 1.2) - 1.483_529_8);
            p.yrot(arm, hy + if right { -FRAC_PI_6 } else { FRAC_PI_6 });
        }
        ArmPose::CrossbowHold => crossbow_hold(p, hx, hy, right),
        ArmPose::CrossbowCharge => crossbow_charge(p, h.charge.0, h.charge.1, right),
        // SpearAnimations.thirdPersonHandUse.
        ArmPose::Spear => {
            let side = usize::from(!right);
            let Some(kinetic) = h.spear[side] else {
                return;
            };
            let (x, y, z) = crate::spear::third_person_arm(
                &kinetic,
                h.spear_ticks[side],
                right,
                (hx, hy),
                h.fall_flying || h.swim > 0.0,
            );
            p.xrot(arm, x);
            p.yrot(arm, y);
            p.get(arm)[5] += z;
        }
    }
}

/// `HumanoidModel.setupAnim` (and `ZombieModel.setupAttackAnimation`).
pub fn humanoid(p: &mut Poses, s: &State, h: &Hum) {
    head(p, s);
    if h.fall_flying {
        p.xrot("head", -std::f32::consts::FRAC_PI_4);
    }
    let (pos, sp) = (s.pos, s.speed / h.fly_speed_scale);
    p.xrot("right_arm", (pos * 0.6662 + PI).mcos() * 2.0 * sp * 0.5);
    p.xrot("left_arm", (pos * 0.6662).mcos() * 2.0 * sp * 0.5);
    p.xrot("right_leg", (pos * 0.6662).mcos() * 1.4 * sp);
    p.xrot("left_leg", (pos * 0.6662 + PI).mcos() * 1.4 * sp);
    p.yrot("right_leg", 0.005);
    p.yrot("left_leg", -0.005);
    p.zrot("right_leg", 0.005);
    p.zrot("left_leg", -0.005);
    if h.passenger {
        p.get("right_arm")[3] += -PI / 5.0;
        p.get("left_arm")[3] += -PI / 5.0;
        p.xrot("right_leg", -1.413_716_7);
        p.yrot("right_leg", PI / 10.0);
        p.zrot("right_leg", 0.078_539_82);
        p.xrot("left_leg", -1.413_716_7);
        p.yrot("left_leg", -PI / 10.0);
        p.zrot("left_leg", -0.078_539_82);
    }
    // The main arm is the right one: the off-hand pose goes first unless it
    // needs both hands.
    for right in application_order(h.right, h.left)
        .into_iter()
        .flatten()
    {
        pose_arm(p, if right { h.right } else { h.left }, right, h);
    }
    // setupAttackAnimation: a WHACK or STAB swing of the swinging hand's arm.
    let hx = p.get("head")[3];
    let swing = s.swing;
    let swing_left = h.swing_right_arm.map_or(h.left_main, |right| !right);
    if swing > 0.0 && h.weapon_swing {
        swing_weapon_down(p, swing, s.age, h.left_main);
    } else if swing > 0.0 {
        let mut body_y = (swing.sqrt() * PI * 2.0).msin() * 0.2;
        if swing_left {
            body_y = -body_y;
        }
        p.yrot("body", body_y);
        let age_scale = if s.baby { 0.5 } else { 1.0 };
        {
            let r = p.get("right_arm");
            r[2] = body_y.msin() * 5.0 * age_scale;
            r[0] = -body_y.mcos() * 5.0 * age_scale;
        }
        {
            let l = p.get("left_arm");
            l[2] = -body_y.msin() * 5.0 * age_scale;
            l[0] = body_y.mcos() * 5.0 * age_scale;
        }
        let arm = if swing_left { "left_arm" } else { "right_arm" };
        if h.stab {
            // SpearAnimations.thirdPersonAttackHand: the arms keep their turn.
            p.get(arm)[3] += crate::spear::third_person_attack_arm(swing);
        } else {
            p.get("right_arm")[4] += body_y;
            p.get("left_arm")[4] += body_y;
            p.get("left_arm")[3] += body_y;
            // Ease.outQuart
            let eased = 1.0 - (1.0 - swing).powi(4);
            let aa = (eased * PI).msin();
            let bb = (swing * PI).msin() * -(hx - 0.7) * 0.75;
            let r = p.get(arm);
            r[3] -= aa * 1.2 + bb;
            r[4] += body_y * 2.0;
            r[5] += (swing * PI).msin() * -0.4;
        }
    }
    // AnimationUtils.animateZombieArms leaves the arms of a spear alone.
    let using_spear = h.right == ArmPose::Spear || h.left == ArmPose::Spear;
    if let Some(aggressive) = h.zombie.filter(|_| !using_spear) {
        // AnimationUtils.animateZombieArms
        let raise = !s.baby || !h.holding;
        let drop = if raise {
            -PI / if aggressive { 1.5 } else { 2.25 }
        } else {
            0.0
        };
        let ym = if raise { 1.0 } else { -1.0 } * (swing * PI).msin();
        let xm = ((1.0 - (1.0 - swing) * (1.0 - swing)) * PI).msin();
        let x = drop + ym * 1.2 - xm * 0.4;
        let y = 0.1 - ym * 0.6;
        // An arm raising a trident keeps its pose.
        if h.right != ArmPose::ThrowTrident {
            p.xrot("right_arm", x);
            p.yrot("right_arm", if raise { -y } else { y });
            p.zrot("right_arm", 0.0);
        }
        if h.left != ArmPose::ThrowTrident {
            p.xrot("left_arm", x);
            p.yrot("left_arm", if raise { y } else { -y });
            p.zrot("left_arm", 0.0);
        }
    }
    if h.crouching {
        p.xrot("body", 0.5);
        p.get("right_arm")[3] += 0.4;
        p.get("left_arm")[3] += 0.4;
        p.get("right_leg")[2] += 4.0;
        p.get("left_leg")[2] += 4.0;
        p.get("head")[1] += 4.2;
        p.get("body")[1] += 3.2;
        p.get("left_arm")[1] += 3.2;
        p.get("right_arm")[1] += 3.2;
    }
    bob(p, "right_arm", s.age, 1.0);
    bob(p, "left_arm", s.age, -1.0);
    if h.swim > 0.0 {
        swim(p, s.pos, h);
    }
}

/// `Mth.rotLerpRad`.
fn rot_lerp_rad(a: f32, from: f32, to: f32) -> f32 {
    let mut diff = to - from;
    while diff < -PI {
        diff += PI * 2.0;
    }
    while diff >= PI {
        diff -= PI * 2.0;
    }
    from + a * diff
}

/// `DrownedModel.setupSwimAnimation`: the arms reach up and sway, the legs
/// kick and the head lies straight.
fn drowned_swim(p: &mut Poses, s: &State, amount: f32) {
    if amount <= 0.0 {
        return;
    }
    let sway = amount * 0.35 * (0.1 * s.age).msin();
    let kick = amount * 0.55 * (0.1 * s.age).msin();
    let reach = -PI * 4.0 / 5.0;
    let (right_x, left_x) = (p.get("right_arm")[3], p.get("left_arm")[3]);
    let (right_z, left_z) = (p.get("right_arm")[5], p.get("left_arm")[5]);
    p.xrot("right_arm", rot_lerp_rad(amount, right_x, reach) + sway);
    p.xrot("left_arm", rot_lerp_rad(amount, left_x, reach) - sway);
    p.zrot("right_arm", rot_lerp_rad(amount, right_z, -0.15));
    p.zrot("left_arm", rot_lerp_rad(amount, left_z, 0.15));
    let (left_leg, right_leg) = (p.get("left_leg")[3], p.get("right_leg")[3]);
    p.xrot("left_leg", left_leg - kick);
    p.xrot("right_leg", right_leg + kick);
    p.xrot("head", 0.0);
}

/// `HumanoidModel.setupSwimAnimation`: the stroke of both arms over 26
/// walk-animation units, the head down and a slow flutter kick. The left arm
/// eases the short way round, the right one linearly, as in vanilla.
fn swim(p: &mut Poses, pos: f32, h: &Hum) {
    let amount = h.swim;
    if !h.fall_flying {
        let x = p.get("head")[3];
        p.xrot(
            "head",
            rot_lerp_rad(amount, x, -std::f32::consts::FRAC_PI_4),
        );
    }
    let swim_pos = pos % 26.0;
    let right_amount = if h.swing_right_arm == Some(true) {
        0.0
    } else {
        amount
    };
    let left_amount = if h.swing_right_arm == Some(false) {
        0.0
    } else {
        amount
    };
    let lerp = |a: f32, from: f32, to: f32| from + a * (to - from);
    let quadratic = |x: f32| -65.0 * x + x * x;
    if !h.using_item {
        // Targets (x, y, z) for the left and right arm.
        let targets = if swim_pos < 14.0 {
            let stroke = 1.870_796_4 * quadratic(swim_pos) / quadratic(14.0);
            Some(([0.0, PI, PI + stroke], [0.0, PI, PI - stroke]))
        } else if swim_pos < 22.0 {
            let t = (swim_pos - 14.0) / 8.0;
            let x = PI / 2.0 * t;
            Some((
                [x, PI, 5.012_389 - 1.870_796_4 * t],
                [x, PI, 1.270_796_3 + 1.870_796_4 * t],
            ))
        } else if swim_pos < 26.0 {
            let t = (swim_pos - 22.0) / 4.0;
            let x = PI / 2.0 - PI / 2.0 * t;
            Some(([x, PI, PI], [x, PI, PI]))
        } else {
            None
        };
        if let Some((left, right)) = targets {
            for (i, target) in left.into_iter().enumerate() {
                let angle = &mut p.get("left_arm")[3 + i];
                *angle = rot_lerp_rad(left_amount, *angle, target);
            }
            for (i, target) in right.into_iter().enumerate() {
                let angle = &mut p.get("right_arm")[3 + i];
                *angle = lerp(right_amount, *angle, target);
            }
        }
    }
    let x = p.get("left_leg")[3];
    p.xrot(
        "left_leg",
        lerp(amount, x, 0.3 * (pos * 0.333_333_34 + PI).mcos()),
    );
    let x = p.get("right_leg")[3];
    p.xrot(
        "right_leg",
        lerp(amount, x, 0.3 * (pos * 0.333_333_34).mcos()),
    );
}

pub fn vanilla_setup(
    m: &Mob,
    s: &State,
    p: &mut Poses,
    w_anims: &Animations,
) {
    if super::body_anim::anim(m, s, p, w_anims) {
        return;
    }
    match m.kind {
        Anim::Camel => super::camel::anim(m, s, p, w_anims),
        Anim::Breeze => super::breeze::anim(m, s, p, w_anims),
        Anim::Sniffer => super::sniffer::anim(m, s, p, w_anims),
        Anim::CopperGolem => super::copper_golem::anim(m, s, p, w_anims),
        Anim::HappyGhast => super::happy_ghast::anim(m, s, p),
        Anim::Nautilus => super::nautilus::anim(m, s, p, w_anims),
        // body_anim::llama runs first.
        Anim::Llama => quadruped(p, s),
        Anim::Warden => super::warden::anim(m, s, p, w_anims),
        Anim::Allay => super::allay::anim(m, s, p),
        Anim::Creaking => super::creaking::anim(m, s, p, w_anims),
        Anim::Squid | Anim::Fish | Anim::Pufferfish | Anim::Dolphin => {
            super::aquatic::anim(m, s, p)
        }
        Anim::Quadruped | Anim::PolarBear | Anim::Panda | Anim::Goat => quadruped(p, s),
        Anim::Sheep => {
            quadruped(p, s);
            // SheepModel: lower the head while eating grass.
            let t = m.extra.anim_ticks;
            let partial = s.partial;
            let pos_scale = if t <= 0 {
                0.0
            } else if (4..=36).contains(&t) {
                1.0
            } else if t < 4 {
                (t as f32 - partial) / 4.0
            } else {
                -((t - 40) as f32 - partial) / 4.0
            };
            let angle = if t > 4 && t <= 36 {
                let f = ((t - 4) as f32 - partial) / 32.0;
                PI / 5.0 + 0.219_911_49 * (f * 28.7).msin()
            } else if t > 0 {
                PI / 5.0
            } else {
                s.x_rot.to_radians()
            };
            let age_scale = if s.baby { 0.5 } else { 1.0 };
            p.get("head")[1] += pos_scale * 9.0 * age_scale;
            p.xrot("head", angle);
        }
        Anim::Chicken => {
            let flap = m.anim.flap_o + (m.anim.flap - m.anim.flap_o) * s.partial;
            let flap_speed =
                m.anim.flap_speed_o + (m.anim.flap_speed - m.anim.flap_speed_o) * s.partial;
            let angle = (flap.msin() + 1.0) * flap_speed;
            p.xrot("right_leg", (s.pos * 0.6662).mcos() * 1.4 * s.speed);
            p.xrot("left_leg", (s.pos * 0.6662 + PI).mcos() * 1.4 * s.speed);
            p.zrot("right_wing", angle);
            p.zrot("left_wing", -angle);
            if !s.baby {
                head(p, s);
            }
        }
        Anim::Zombie
        | Anim::Drowned
        | Anim::ZombieVillager
        | Anim::ZombifiedPiglin
        | Anim::Humanoid { zombie_arms: true } => {
            let [main, off] = humanoid_arm_poses(m, s.swing);
            let mut h = if m.main_arm_left() {
                Hum::new(off, main)
            } else {
                Hum::new(main, off)
            };
            h.left_main = m.main_arm_left();
            humanoid_spears(m, &mut h, s.partial);
            h.charge = (m.extra.charge_time.max(1) as f32, m.extra.using_item as f32);
            h.zombie = Some(m.aggressive);
            h.holding = m.extra.main_hand_id().is_some();
            h.crouching = m.extra.crouching;
            h.passenger = m.extra.passenger;
            humanoid(p, s, &h);
            if m.kind == Anim::Drowned {
                drowned_swim(p, s, m.extra.swim.amount(s.partial));
            }
            if m.kind == Anim::ZombifiedPiglin {
                super::piglin::ears(p, s);
            }
        }
        Anim::Skeleton | Anim::Humanoid { zombie_arms: false } => {
            let bow = m.extra.main_hand_id() == Some("minecraft:bow");
            let player = matches!(m.kind, Anim::Humanoid { .. });
            let [pose, off] = humanoid_arm_poses(m, s.swing);
            let mut h = if m.main_arm_left() {
                Hum::new(off, pose)
            } else {
                Hum::new(pose, off)
            };
            h.charge = (m.extra.charge_time.max(1) as f32, m.extra.using_item as f32);
            h.fall_flying = m.extra.fall_flying;
            if h.fall_flying {
                let v = m.velocity;
                h.fly_speed_scale =
                    (((v.x * v.x + v.y * v.y + v.z * v.z) as f32 / 0.2).powi(3)).max(1.0);
            }
            h.crouching = m.extra.crouching;
            h.passenger = m.extra.passenger;
            h.swim = m.extra.swim.amount(s.partial);
            h.using_item = m.extra.using_item > 0;
            h.swing_right_arm = m.extra.swing_right_arm;
            h.stab = m.extra.swing_stab;
            h.left_main = m.main_arm_left();
            humanoid_spears(m, &mut h, s.partial);
            humanoid(p, s, &h);
            if player {
                player_model_visibility(p, m.extra.hidden_model_parts, m.extra.spectator);
            }
            if m.aggressive && !bow {
                // SkeletonModel melee pose.
                let sw = s.swing;
                let s2 = (sw * PI).msin();
                let s1 = ((1.0 - (1.0 - sw) * (1.0 - sw)) * PI).msin();
                p.zrot("right_arm", 0.0);
                p.zrot("left_arm", 0.0);
                p.yrot("right_arm", -(0.1 - s2 * 0.6));
                p.yrot("left_arm", 0.1 - s2 * 0.6);
                p.xrot("right_arm", -PI / 2.0 - (s2 * 1.2 - s1 * 0.4));
                p.xrot("left_arm", -PI / 2.0 - (s2 * 1.2 - s1 * 0.4));
                bob(p, "right_arm", s.age, 1.0);
                bob(p, "left_arm", s.age, -1.0);
            }
            // BoggedModel.setupAnim: the mushrooms on the head come off once sheared.
            if m.species() == Species::Bogged {
                p.visible("mushrooms", !m.extra.sheared);
            }
        }
        Anim::Witch => super::witch::anim(m, s, p),
        Anim::Villager => super::villager::anim(m, s, p),
        Anim::Wolf => super::tame::anim(m, s, p),
        Anim::IronGolem => super::golem::iron_anim(m, s, p),
        Anim::Illager => super::illager::anim(m, s, p),
        Anim::Piglin => super::piglin::piglin_anim(m, s, p),
        Anim::Phantom => super::phantom::anim(m, s, p),
        Anim::Guardian => super::guardian::anim(m, s, p),
        Anim::Vex => super::vex::anim(m, s, p),
        Anim::Wither => super::wither::anim(m, s, p),
        Anim::Ravager => super::ravager::anim(m, s, p),
        Anim::Shulker => super::shulker::anim(m, s, p),
        Anim::Horse => {
            super::equine::anim(m, s, p);
            // DonkeyModel: the chests show once fitted.
            if !m.extra.chested {
                for part in ["left_chest", "right_chest"] {
                    p.visible(part, false);
                }
            }
            // EquineSaddleModel.setupAnim: the reins show only while ridden
            // (`isRidden` is `Entity.isVehicle`: a player or a mob rides it).
            for part in ["left_saddle_line", "right_saddle_line"] {
                p.visible(part, m.extra.ridden);
            }
        }
        Anim::Hoglin => super::piglin::hoglin_anim(m, s, p),
        Anim::Blaze => super::nether::blaze_anim(s, p),
        Anim::Ghast => super::nether::ghast_anim(s, p),
        Anim::Feline => super::tame::cat_anim(m, s, p),
        Anim::Enderman => super::enderman::anim(m, s, p),
        Anim::Slime | Anim::MagmaCube => super::cube::anim(m, s, p),
        Anim::Creeper => {
            head(p, s);
            // CreeperModel binds its fields to the opposite-side parts, so the
            // left formulas drive the right parts and the reverse.
            p.xrot("left_hind_leg", (s.pos * 0.6662).mcos() * 1.4 * s.speed);
            p.xrot(
                "right_hind_leg",
                (s.pos * 0.6662 + PI).mcos() * 1.4 * s.speed,
            );
            p.xrot(
                "left_front_leg",
                (s.pos * 0.6662 + PI).mcos() * 1.4 * s.speed,
            );
            p.xrot("right_front_leg", (s.pos * 0.6662).mcos() * 1.4 * s.speed);
        }
        Anim::Spider => {
            head(p, s);
            let pos = s.pos * 0.6662;
            let sp = s.speed;
            let swing = |o: f32| -((pos * 2.0 + o).mcos() * 0.4) * sp;
            let step = |o: f32| ((pos + o).msin() * 0.4).abs() * sp;
            let legs = [
                ("right_hind_leg", "left_hind_leg", 0.0f32, 0.0f32),
                ("right_middle_hind_leg", "left_middle_hind_leg", PI, PI),
                (
                    "right_middle_front_leg",
                    "left_middle_front_leg",
                    PI / 2.0,
                    PI / 2.0,
                ),
                (
                    "right_front_leg",
                    "left_front_leg",
                    PI * 3.0 / 2.0,
                    PI * 3.0 / 2.0,
                ),
            ];
            for (right, left, so, to) in legs {
                let (sw, st) = (swing(so), step(to));
                p.get(right)[4] += sw;
                p.get(left)[4] -= sw;
                p.get(right)[5] += st;
                p.get(left)[5] -= st;
            }
        }
        _ => {
            if p.has("head") {
                head(p, s);
            }
            if p.has("right_hind_leg") {
                quadruped(p, s);
            }
        }
    }
}

/// `PlayerModel.setupAnim`'s visibility: a spectator shows only its head (`showBody`), and the
/// skin layers the player hid (`PlayerModelPart`, bit set = hidden) are off.
fn player_model_visibility(p: &mut Poses, hidden: u8, spectator: bool) {
    for part in ["body", "right_arm", "left_arm", "right_leg", "left_leg"] {
        p.visible(part, !spectator);
    }
    for (bit, part) in [
        (1, "jacket"),
        (2, "left_sleeve"),
        (3, "right_sleeve"),
        (4, "left_pants"),
        (5, "right_pants"),
        (6, "hat"),
    ] {
        p.visible(part, hidden & (1 << bit) == 0);
    }
}

