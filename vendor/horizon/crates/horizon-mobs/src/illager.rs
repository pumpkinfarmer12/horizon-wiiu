use crate::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ArmPose {
    BowAndArrow,
    Spellcasting,
    Crossed,
    Celebrating,
    Neutral,
    Attacking,
    CrossbowHold,
    CrossbowCharge,
    Bow,
}

/// `Pillager` / `Vindicator.getArmPose`.
fn holding_crossbow(m: &Mob) -> bool {
    m.extra.hands.contains(&Some("minecraft:crossbow"))
}
fn celebrating(m: &Mob) -> bool {
    m.extra.celebrating
}
fn hide(p: &mut Poses, part: &str) {
    p.visible(part, false);
}
fn arm_pose(m: &Mob) -> ArmPose {
    match m.species() {
        Species::Pillager => {
            if m.extra.flag {
                ArmPose::CrossbowCharge
            } else if holding_crossbow(m) {
                ArmPose::CrossbowHold
            } else if m.aggressive {
                ArmPose::Attacking
            } else {
                ArmPose::Neutral
            }
        }
        Species::Illusioner if m.extra.variant2 != 0 => ArmPose::Spellcasting,
        Species::Illusioner if m.aggressive => ArmPose::Bow,
        Species::Illusioner => ArmPose::Crossed,
        Species::Evoker if m.extra.variant2 != 0 => ArmPose::Spellcasting,
        Species::Evoker if celebrating(m) => ArmPose::Celebrating,
        Species::Evoker => ArmPose::Crossed,
        _ => {
            if m.aggressive {
                ArmPose::Attacking
            } else if celebrating(m) {
                ArmPose::Celebrating
            } else {
                ArmPose::Crossed
            }
        }
    }
}

/// Whether the held item shows (vindicators only draw their axe when angry).
pub fn shows_item(m: &Mob) -> bool {
    match m.species() {
        Species::Vindicator => m.aggressive,
        Species::Illusioner => m.extra.variant2 != 0 || m.aggressive,
        _ => true,
    }
}

/// `IllagerModel.setupAnim`.
pub fn anim(m: &Mob, s: &State, p: &mut Poses) {
    anim_pose(m, s, p, arm_pose(m));
}

/// `IllagerModel.setupAnim` for a given arm pose.
pub fn anim_pose(m: &Mob, s: &State, p: &mut Poses, pose: ArmPose) {
    // IllagerModel hides the hat; the illusioner's renderer shows it.
    if m.species() != Species::Illusioner {
        hide(p, "hat");
    }
    let (hy, hx) = (s.y_rot.to_radians(), s.x_rot.to_radians());
    p.yrot("head", hy);
    p.xrot("head", hx);
    let (pos, sp) = (s.pos, s.speed);
    if m.extra.passenger {
        for arm in ["right_arm", "left_arm"] {
            p.xrot(arm, -PI / 5.0);
            p.yrot(arm, 0.0);
            p.zrot(arm, 0.0);
        }
        p.xrot("right_leg", -1.413_716_7);
        p.yrot("right_leg", PI / 10.0);
        p.zrot("right_leg", 0.078_539_82);
        p.xrot("left_leg", -1.413_716_7);
        p.yrot("left_leg", -PI / 10.0);
        p.zrot("left_leg", -0.078_539_82);
    } else {
        p.xrot("right_arm", (pos * 0.6662 + PI).mcos() * 2.0 * sp * 0.5);
        p.yrot("right_arm", 0.0);
        p.zrot("right_arm", 0.0);
        p.xrot("left_arm", (pos * 0.6662).mcos() * 2.0 * sp * 0.5);
        p.yrot("left_arm", 0.0);
        p.zrot("left_arm", 0.0);
        p.xrot("right_leg", (pos * 0.6662).mcos() * 1.4 * sp * 0.5);
        p.yrot("right_leg", 0.0);
        p.zrot("right_leg", 0.0);
        p.xrot("left_leg", (pos * 0.6662 + PI).mcos() * 1.4 * sp * 0.5);
        p.yrot("left_leg", 0.0);
        p.zrot("left_leg", 0.0);
    }
    match pose {
        ArmPose::Attacking => {
            if m.extra.main_hand_id().is_none() {
                // animateZombieArms + bobArms
                let swing = s.swing;
                let a = (swing * PI).msin();
                let b = ((1.0 - (1.0 - swing) * (1.0 - swing)) * PI).msin();
                p.zrot("right_arm", 0.0);
                p.zrot("left_arm", 0.0);
                p.yrot("right_arm", -(0.1 - a * 0.6));
                p.yrot("left_arm", 0.1 - a * 0.6);
                let x = -PI / 1.5;
                p.xrot("right_arm", x + a * 1.2 - b * 0.4);
                p.xrot("left_arm", x + a * 1.2 - b * 0.4);
            } else {
                // swingWeaponDown: the main arm swings down.
                let (main, off) = if m.main_arm_left() {
                    ("left_arm", "right_arm")
                } else {
                    ("right_arm", "left_arm")
                };
                let swing = s.swing;
                let a2 = (swing * PI).msin();
                let a = ((1.0 - (1.0 - swing) * (1.0 - swing)) * PI).msin();
                p.zrot("right_arm", 0.0);
                p.zrot("left_arm", 0.0);
                p.yrot("right_arm", PI / 20.0);
                p.yrot("left_arm", -PI / 20.0);
                p.xrot(
                    main,
                    -1.884_955_8 + (s.age * 0.09).mcos() * 0.15 + (a2 * 2.2 - a * 0.4),
                );
                p.xrot(
                    off,
                    -0.0 + (s.age * 0.19).mcos() * 0.5 + (a2 * 1.2 - a * 0.4),
                );
            }
            let bob = |p: &mut Poses, part: &str, sign: f32| {
                let v = p.get(part);
                v[5] += sign * ((s.age * 0.09).mcos() * 0.05 + 0.05);
                v[3] += sign * (s.age * 0.067).msin() * 0.05;
            };
            bob(p, "right_arm", 1.0);
            bob(p, "left_arm", -1.0);
        }
        ArmPose::Bow => {
            p.yrot("right_arm", -0.1 + hy);
            p.xrot("right_arm", -PI / 2.0 + hx);
            p.xrot("left_arm", -0.942_477_9 + hx);
            p.yrot("left_arm", hy - 0.4);
            p.zrot("left_arm", PI / 2.0);
        }
        ArmPose::CrossbowHold => {
            p.yrot("right_arm", -0.3 + hy);
            p.yrot("left_arm", 0.6 + hy);
            p.xrot("right_arm", -PI / 2.0 + hx + 0.1);
            p.xrot("left_arm", -1.5 + hx);
        }
        ArmPose::CrossbowCharge => {
            p.yrot("right_arm", -0.8);
            p.xrot("right_arm", -0.970_796_35);
            let charge = 25 as f32;
            let a = (m.extra.using_item as f32 + s.partial).clamp(0.0, charge) / charge;
            p.yrot("left_arm", 0.4 + (0.85 - 0.4) * a);
            p.xrot("left_arm", -0.970_796_35 + (-PI / 2.0 + 0.970_796_35) * a);
        }
        ArmPose::Spellcasting => {
            for (arm, x, z_rot) in [
                ("right_arm", -5.0, PI * 0.75),
                ("left_arm", 5.0, -PI * 0.75),
            ] {
                let v = p.get(arm);
                v[2] = 0.0;
                v[0] = x;
                v[3] = (s.age * 0.6662).mcos() * 0.25;
                v[4] = 0.0;
                v[5] = z_rot;
            }
        }
        ArmPose::Celebrating => {
            for (arm, x, z_rot) in [
                ("right_arm", -5.0, 2.670_354),
                ("left_arm", 5.0, -PI * 0.75),
            ] {
                let v = p.get(arm);
                v[2] = 0.0;
                v[0] = x;
                v[3] = (s.age * 0.6662).mcos() * 0.05;
                v[4] = 0.0;
                v[5] = z_rot;
            }
        }
        ArmPose::BowAndArrow => {
            p.yrot("right_arm", -0.1 + hy);
            p.xrot("right_arm", -PI / 2.0 + hx);
            p.xrot("left_arm", -0.942_477_9 + hx);
            p.yrot("left_arm", hy - 0.4);
            p.zrot("left_arm", PI / 2.0);
        }
        ArmPose::Crossed | ArmPose::Neutral => {}
    }
    if pose == ArmPose::Crossed {
        hide(p, "left_arm");
        hide(p, "right_arm");
    } else {
        hide(p, "arms");
    }
}

