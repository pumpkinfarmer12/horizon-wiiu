use crate::prelude::*;

/// `HappyGhastModel.setupAnim`: the tentacles, and the body squeezed under a harness.
pub fn anim(m: &Mob, s: &State, p: &mut Poses) {
    // HappyGhastHarnessModel.setupAnim: the goggles down while ridden
    // (vanilla's literal -0.7854, not -PI/4).
    #[allow(clippy::approx_constant)]
    if p.has("goggles") {
        let g = p.get("goggles");
        if m.extra.ridden {
            g[3] = 0.0;
            g[1] = 14.0;
        } else {
            g[3] = -0.7854;
            g[1] = 9.0;
        }
    }
    if m.extra.body.is_some() {
        let b = p.get("body");
        b[6] = 0.9375;
        b[7] = 0.9375;
        b[8] = 0.9375;
    }
    super::nether::ghast_anim(s, p);
}

