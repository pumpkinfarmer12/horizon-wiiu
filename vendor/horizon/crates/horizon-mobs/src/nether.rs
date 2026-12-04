use crate::prelude::*;

/// `BlazeModel.setupAnim`: three rings of rods circling and bobbing.
pub fn blaze_anim(s: &State, p: &mut Poses) {
    let age = s.age;
    let mut angle = age * PI * -0.1;
    for i in 0..4 {
        let part = p.get(Key::numbered("part", i as usize));
        part[1] = -2.0 + ((i * 2) as f32 + age).mul_add(0.25, 0.0).mcos();
        part[0] = angle.mcos() * 9.0;
        part[2] = angle.msin() * 9.0;
        angle += PI / 2.0;
    }
    angle = PI / 4.0 + age * PI * 0.03;
    for i in 4..8 {
        let part = p.get(Key::numbered("part", i as usize));
        part[1] = 2.0 + (((i * 2) as f32 + age) * 0.25).mcos();
        part[0] = angle.mcos() * 7.0;
        part[2] = angle.msin() * 7.0;
        angle += PI / 2.0;
    }
    angle = 0.471_238_94 + age * PI * -0.05;
    for i in 8..12 {
        let part = p.get(Key::numbered("part", i as usize));
        part[1] = 11.0 + ((i as f32 * 1.5 + age) * 0.5).mcos();
        part[0] = angle.mcos() * 5.0;
        part[2] = angle.msin() * 5.0;
        angle += PI / 2.0;
    }
    p.yrot("head", s.y_rot.to_radians());
    p.xrot("head", s.x_rot.to_radians());
}

/// `GhastModel.animateTentacles`.
pub fn ghast_anim(s: &State, p: &mut Poses) {
    for i in 0..9 {
        let name = Key::numbered("tentacle", i as usize);
        if p.has(name) {
            p.xrot(name, 0.2 * (s.age * 0.3 + i as f32).msin() + 0.4);
        }
    }
}

