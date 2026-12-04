//! Entity models: every mob's parts and polygons (as Horizon exported them from the game), and one
//! image with all their textures.

use std::collections::HashMap;
use std::path::Path;

use serde_json::Value;

use crate::species::SPECIES;
use crate::{read_rgba, strip};

pub const WIDTH: usize = 2048;

/// What armour is made of, in the app's order.
pub const ARMOUR: [&str; 8] = ["leather", "copper", "chainmail", "iron", "gold", "diamond", "netherite", "turtle_scute"];

// How a part moves, as the app reads it.
const STILL: u8 = 0;
const HEAD: u8 = 1;
/// Swings with the walk: this way, or the other.
const LEG: u8 = 2;
const LEG_OPPOSITE: u8 = 3;
const ARM: u8 = 4;
const ARM_OPPOSITE: u8 = 5;
/// Held out in front.
const ARM_FORWARD: u8 = 6;
/// The middle of something that stands like a person: it bends when sneaking.
const BODY: u8 = 7;
/// An armour stand's, which never turns.
const PLATE: u8 = 8;

/// How a kind of entity stands, as the app reads it.
const LIVING: u8 = 0;
const BOAT: u8 = 1;
const MINECART: u8 = 2;
/// Flies point first.
const ARROW: u8 = 3;
/// Looks the other way.
const DRAGON: u8 = 4;
/// An item's picture, always towards the eye.
const THROWN: u8 = 5;
/// Turned by its yaw and pitch.
const FLOATS: u8 = 6;

/// Players' skins: the game's own (DefaultPlayerSkin's order), then room for fetched ones, on the wide
/// model and then on the slim one.
const OWN_SKINS: [&str; 9] = ["alex", "ari", "efe", "kai", "makena", "noor", "steve", "sunny", "zuri"];
pub const FETCHED: usize = 48;
pub const SKINS: usize = 18 + FETCHED * 2;

/// A skin's texture, and whether it is for the slim model.
pub fn skin(i: usize) -> (String, bool) {
    match i {
        0..18 => (format!("entity/player/{}/{}", if i < 9 { "slim" } else { "wide" }, OWN_SKINS[i % 9]), i < 9),
        _ => (format!("fetched{}", (i - 18) % FETCHED), i - 18 >= FETCHED),
    }
}

/// What a layer's model is chosen by, as the app reads it.
const FIRST: u8 = 0;
const VARIANT: u8 = 1;
const SECOND: u8 = 2;
const THIRD: u8 = 3;
const SKIN: u8 = 4;
/// By the item on its body, each model with its item's number.
const BODY_ITEM: u8 = 5;
/// Three a variant: wild, tame, angry.
const WOLF: u8 = 6;
/// A panda's two genes.
const GENE: u8 = 7;

// What a layer is dyed like.
const WHITE: u8 = 0;
const COLOR: u8 = 1;
const WOOL: u8 = 2;
const SECOND_DYE: u8 = 3;
const THIRD_DYE: u8 = 4;

// When a layer shows.
const ALWAYS: u8 = 0;
const TAME: u8 = 1;
const UNSHEARED: u8 = 2;
const SADDLED: u8 = 3;
const HAS_JOB: u8 = 4;
const DYED: u8 = 5;

// How it shines.
const LIT: u8 = 0;
const GLOWS: u8 = 1;
const SEE_THROUGH: u8 = 2;

/// Registries whose order the server has, with the names in ours.
pub const REGISTRIES: [(&str, &[&str]); 7] = [
    ("minecraft:cat_variant", &["tabby", "black", "red", "siamese", "british_shorthair", "calico", "persian", "ragdoll", "white", "jellie", "all_black"]),
    ("minecraft:wolf_variant", &["pale", "spotted", "snowy", "black", "ashen", "rusty", "woods", "chestnut", "striped"]),
    ("minecraft:frog_variant", &["temperate", "warm", "cold"]),
    ("minecraft:pig_variant", &["temperate", "warm", "cold"]),
    ("minecraft:cow_variant", &["temperate", "warm", "cold"]),
    ("minecraft:chicken_variant", &["temperate", "warm", "cold"]),
    ("minecraft:zombie_nautilus_variant", &["temperate", "warm"]),
];

struct Layer {
    pick: u8,
    tint: u8,
    when: u8,
    shine: u8,
    /// Model layer and texture; for BODY_ITEM with the item.
    list: Vec<(String, String, u16)>,
}

impl Layer {
    fn one(model: &str, texture: &str) -> Layer {
        Layer { pick: FIRST, tint: WHITE, when: ALWAYS, shine: LIT, list: vec![(format!("{model}#main"), texture.into(), 0)] }
    }

    fn each(pick: u8, model: &str, textures: impl IntoIterator<Item = String>) -> Layer {
        Layer { pick, list: textures.into_iter().map(|t| (if model.contains('#') { model.into() } else { format!("{model}#main") }, t, 0)).collect(), ..Layer::one("", "") }
    }

    fn over(model: &str, texture: &str) -> Layer {
        Layer { list: vec![(model.into(), texture.into(), 0)], ..Layer::one("", "") }
    }

    fn when(self, when: u8) -> Layer {
        Layer { when, ..self }
    }

    fn tint(self, tint: u8) -> Layer {
        Layer { tint, ..self }
    }

    fn shine(self, shine: u8) -> Layer {
        Layer { shine, ..self }
    }
}

#[derive(Default)]
pub struct Entities {
    models: Vec<u8>,
    count: u32,
    index: HashMap<(String, String), Option<u16>>,
    /// Where each texture is in the image, and its size.
    places: HashMap<String, Option<[usize; 4]>>,
    pub image: Vec<u8>,
    shelf: (usize, usize, usize),
    pub missing: Vec<String>,
}

impl Entities {
    pub fn height(&self) -> usize {
        self.image.len() / 4 / WIDTH
    }

    /// Puts a texture in the image, on shelves.
    pub fn texture(&mut self, assets: &Path, name: &str) -> Option<[usize; 4]> {
        if let Some(p) = self.places.get(name) {
            return *p;
        }
        // Room for a skin that is fetched later.
        let file = if name.starts_with("fetched") { Some((vec![0; 64 * 64 * 4], 64)) } else { read_rgba(&assets.join(format!("textures/{name}.png"))) };
        let place = file.map(|(px, w)| {
            let h = px.len() / 4 / w;
            let (mut x, mut y, mut tall) = self.shelf;
            if x + w > WIDTH {
                (x, y, tall) = (0, y + tall, 0);
            }
            if (y + h) * WIDTH * 4 > self.image.len() {
                self.image.resize((y + h) * WIDTH * 4, 0);
            }
            for row in 0..h {
                self.image[((y + row) * WIDTH + x) * 4..][..w * 4].copy_from_slice(&px[row * w * 4..][..w * 4]);
            }
            self.shelf = (x + w, y, tall.max(h));
            [x, y, w, h]
        });
        self.places.insert(name.into(), place);
        place
    }

    /// The number of a model with a texture; none if either is missing. `family` is how it moves.
    /// UVs are texels of the image times 16: the app divides by its size.
    pub fn model(&mut self, all: &Value, assets: &Path, layer: &str, texture: &str, family: &str) -> Option<u16> {
        self.posed_as(all, assets, layer, texture, family, &[], "")
    }

    /// A model with some of its parts' places changed: part, which of its nine numbers, the number.
    pub fn posed(&mut self, all: &Value, assets: &Path, layer: &str, texture: &str, poses: &[(&str, usize, f64)], name: &str) -> Option<u16> {
        self.posed_as(all, assets, layer, texture, "Still", poses, name)
    }

    #[allow(clippy::too_many_arguments)]
    fn posed_as(&mut self, all: &Value, assets: &Path, layer: &str, texture: &str, family: &str, poses: &[(&str, usize, f64)], name: &str) -> Option<u16> {
        let key = (format!("{layer}{name}"), texture.to_string());
        if let Some(m) = self.index.get(&key) {
            return *m;
        }
        let made = all.get(format!("minecraft:{layer}")).and_then(|root| {
            let place = self.texture(assets, texture)?;
            let mut parts = Vec::new();
            flatten(root, "", 255, family, &mut parts);
            self.models.extend_from_slice(&(parts.len() as u16).to_be_bytes());
            for (part, parent, anim, called) in parts {
                self.models.extend_from_slice(&[parent, anim]);
                for (i, v) in part["pose"].as_array()?.iter().enumerate() {
                    let v = poses.iter().find(|p| p.0 == called && p.1 == i).map_or(v.as_f64()?, |p| p.2);
                    self.models.extend_from_slice(&(v as f32).to_be_bytes());
                }
                let (polygons, normals) = (part["polygons"].as_array()?, part["normals"].as_array()?);
                self.models.extend_from_slice(&(polygons.len() as u16).to_be_bytes());
                for (p, n) in polygons.iter().zip(normals) {
                    let corners: Vec<[f64; 5]> = p.as_array()?.iter().map(|c| std::array::from_fn(|i| c[i].as_f64().unwrap_or(0.0))).collect();
                    let middle: [f64; 2] = std::array::from_fn(|i| corners.iter().map(|c| c[3 + i]).sum::<f64>() / corners.len() as f64);
                    for v in n.as_array()? {
                        self.models.extend_from_slice(&(v.as_f64()? as f32).to_be_bytes());
                    }
                    for c in &corners {
                        for v in &c[..3] {
                            self.models.extend_from_slice(&(*v as f32).to_be_bytes());
                        }
                        for i in 0..2 {
                            // A little inwards, so a side never shows its neighbour's texels.
                            let texel = place[i] as f64 + c[3 + i] * place[2 + i] as f64 - (c[3 + i] - middle[i]).signum() * 0.07;
                            self.models.extend_from_slice(&((texel * 16.0).round().clamp(0.0, 65535.0) as u16).to_be_bytes());
                        }
                    }
                }
            }
            self.count += 1;
            Some((self.count - 1) as u16)
        });
        if made.is_none() {
            self.missing.push(format!("{layer} {texture}"));
        }
        self.index.insert(key, made);
        made
    }

    /// What an entity type is drawn with: how it stands, where its looks start (variant, second,
    /// third, colour), which data changes them, then the layers of a grown one and of a baby.
    pub fn describe(&mut self, all: &Value, assets: &Path, name: &str, item: &dyn Fn(&str) -> Option<u16>) -> Vec<u8> {
        let short = strip(name);
        let mut stands = LIVING;
        let mut family = "Still";
        let mut start = [0u8; 4];
        // The slot of its data, and what it is: see the app's `Says`.
        let mut slots: Vec<(u8, u8)> = Vec::new();
        let mut grown: Vec<Layer> = Vec::new();
        let mut baby: Vec<Layer> = Vec::new();
        let there = |t: &str| assets.join(format!("textures/{t}.png")).exists();
        let has = |m: &str| all.get(format!("minecraft:{m}")).is_some();
        if let Some((_, model, texture, moves)) = SPECIES.iter().find(|s| s.0 == short) {
            family = moves;
            grown.push(Layer::one(model, texture));
            if has(&format!("{model}_baby#main")) && there(&format!("{texture}_baby")) {
                baby.push(Layer::one(&format!("{model}_baby"), &format!("{texture}_baby")));
            }
        }
        // MobRenderers' own textures and layers (Horizon's `mobs/render.rs`), in the slots of
        // `remote_mob_data.rs`.
        let names = |i: usize| REGISTRIES[i].1.iter().map(|n| (*n).to_string());
        let climate = |kind: &str, baby: &str, i: usize| names(i).map(|n| format!("entity/{kind}/{kind}_{n}{baby}")).collect::<Vec<_>>();
        match short {
            "cat" => {
                for (list, b) in [(&mut grown, ""), (&mut baby, "_baby")] {
                    *list = vec![
                        Layer::each(VARIANT, &format!("cat{b}"), names(0).map(|n| format!("entity/cat/cat_{n}{b}"))),
                        Layer::over(&format!("cat{b}#collar"), &format!("entity/cat/cat_collar{b}")).when(TAME).tint(COLOR),
                    ];
                }
                (start, slots) = ([1, 0, 0, 14], vec![(20, 0x20), (18, 4), (23, 3)]);
            }
            "wolf" => {
                for (list, b) in [(&mut grown, ""), (&mut baby, "_baby")] {
                    let files = names(1).map(|n| if n == "pale" { "wolf".to_string() } else { format!("wolf_{n}") });
                    *list = vec![
                        Layer::each(WOLF, &format!("wolf{b}"), files.flat_map(|f| ["", "_tame", "_angry"].map(|s| format!("entity/wolf/{f}{s}{b}")))),
                        Layer::over(&format!("wolf{b}#main"), &format!("entity/wolf/wolf_collar{b}")).when(TAME).tint(COLOR),
                    ];
                }
                grown.push(Layer { pick: BODY_ITEM, list: item("wolf_armor").map(|i| ("wolf_armor#main".into(), "entity/equipment/wolf_body/armadillo_scute".into(), i)).into_iter().collect(), ..Layer::one("", "") });
                (start, slots) = ([0, 0, 0, 14], vec![(23, 0x21), (18, 4), (21, 3)]);
            }
            "frog" => (grown, slots) = (vec![Layer::each(VARIANT, "frog", climate("frog", "", 2))], vec![(18, 0x22)]),
            "pig" | "cow" | "chicken" => {
                let i = match short {
                    "pig" => 3,
                    "cow" => 4,
                    _ => 5,
                };
                for (list, b) in [(&mut grown, ""), (&mut baby, "_baby")] {
                    let mut l = Layer::each(VARIANT, &format!("{short}{b}"), climate(short, b, i));
                    for (n, m) in [(1, "warm"), (2, "cold")] {
                        let model = format!("{m}_{short}{b}#main");
                        if has(&model) {
                            l.list[n].0 = model;
                        }
                    }
                    *list = vec![l];
                }
                if short == "pig" {
                    grown.push(Layer::over("pig#saddle", "entity/equipment/pig_saddle/saddle").when(SADDLED));
                }
                slots = vec![(if short == "pig" { 19 } else { 18 }, 0x20 + i as u8)];
            }
            "mooshroom" => {
                for (list, b) in [(&mut grown, ""), (&mut baby, "_baby")] {
                    *list = vec![Layer::each(VARIANT, &format!("mooshroom{b}"), ["red", "brown"].map(|n| format!("entity/cow/mooshroom_{n}{b}")))];
                }
                slots = vec![(18, 1)];
            }
            "sheep" => {
                grown.push(Layer::over("sheep#wool_undercoat", "entity/sheep/sheep_wool_undercoat").when(DYED).tint(WOOL));
                grown.push(Layer::over("sheep#wool", "entity/sheep/sheep_wool").when(UNSHEARED).tint(WOOL));
                baby.push(Layer::over("sheep_baby#wool", "entity/sheep/sheep_wool_baby").when(UNSHEARED).tint(WOOL));
                slots = vec![(18, 5)];
            }
            "rabbit" => {
                for (list, b) in [(&mut grown, ""), (&mut baby, "_baby")] {
                    let names = ["brown", "white", "black", "white_splotched", "gold", "salt"];
                    *list = vec![Layer::each(VARIANT, &format!("rabbit{b}"), names.map(|n| format!("entity/rabbit/rabbit_{n}{b}")))];
                }
                slots = vec![(18, 1)];
            }
            "parrot" => {
                grown = vec![Layer::each(VARIANT, "parrot", ["red_blue", "blue", "green", "yellow_blue", "grey"].map(|n| format!("entity/parrot/parrot_{n}")))];
                slots = vec![(20, 1)];
            }
            "axolotl" => {
                for (list, b) in [(&mut grown, ""), (&mut baby, "_baby")] {
                    *list = vec![Layer::each(VARIANT, &format!("axolotl{b}"), ["lucy", "wild", "gold", "cyan", "blue"].map(|n| format!("entity/axolotl/axolotl_{n}{b}")))];
                }
                slots = vec![(18, 1)];
            }
            "llama" | "trader_llama" => {
                for (list, b) in [(&mut grown, ""), (&mut baby, "_baby")] {
                    *list = vec![Layer::each(VARIANT, &format!("{short}{b}"), ["creamy", "white", "brown", "gray"].map(|n| format!("entity/llama/llama_{n}{b}")))];
                }
                let carpets = crate::fixtures::DYES.iter().filter_map(|(d, _)| Some(("llama#decor".to_string(), format!("entity/equipment/llama_body/{d}"), item(&format!("{d}_carpet"))?)));
                grown.push(Layer { pick: BODY_ITEM, list: carpets.collect(), ..Layer::one("", "") });
                if short == "trader_llama" {
                    grown.push(Layer::over("llama#decor", "entity/equipment/llama_body/trader_llama"));
                }
                slots = vec![(21, 1)];
            }
            "fox" => {
                for (list, b) in [(&mut grown, ""), (&mut baby, "_baby")] {
                    *list = vec![Layer::each(VARIANT, &format!("fox{b}"), ["", "_snow"].map(|n| format!("entity/fox/fox{n}{b}")))];
                }
                slots = vec![(18, 1)];
            }
            "panda" => {
                let genes = ["normal", "lazy", "worried", "playful", "brown", "weak", "aggressive"];
                grown = vec![Layer::each(GENE, "panda", genes.map(|g| if g == "normal" { "entity/panda/panda".into() } else { format!("entity/panda/panda_{g}") }))];
                baby = vec![Layer::each(GENE, "panda_baby", genes.map(|g| if g == "normal" { "entity/panda/panda_baby".into() } else { format!("entity/panda/{g}_panda_baby") }))];
                slots = vec![(21, 1), (22, 11)];
            }
            "horse" => {
                for (list, b) in [(&mut grown, ""), (&mut baby, "_baby")] {
                    let model = format!("horse{b}");
                    *list = vec![
                        Layer::each(VARIANT, &model, ["white", "creamy", "chestnut", "brown", "black", "gray", "darkbrown"].map(|n| format!("entity/horse/horse_{n}{b}"))),
                        Layer::each(SECOND, &model, ["", "white", "whitefield", "whitedots", "blackdots"].map(|n| if n.is_empty() { String::new() } else { format!("entity/horse/horse_markings_{n}{b}") })),
                    ];
                }
                let armour = ["leather", "copper", "iron", "golden", "diamond", "netherite"].iter().filter_map(|m| {
                    let file = if *m == "golden" { "gold" } else { m };
                    Some(("horse_armor#main".to_string(), format!("entity/equipment/horse_body/{file}"), item(&format!("{m}_horse_armor"))?))
                });
                grown.push(Layer { pick: BODY_ITEM, list: armour.collect(), ..Layer::one("", "") });
                slots = vec![(19, 6)];
            }
            "tropical_fish" => {
                let sizes = [("small", "a"), ("large", "b")];
                let body = sizes.iter().flat_map(|(m, l)| (0..6).map(move |_| (format!("tropical_fish_{m}#main"), format!("entity/fish/tropical_{l}"), 0)));
                let pattern = sizes.iter().flat_map(|(m, l)| (1..7).map(move |n| (format!("tropical_fish_{m}#pattern"), format!("entity/fish/tropical_{l}_pattern_{n}"), 0)));
                grown = vec![
                    Layer { pick: VARIANT, tint: SECOND_DYE, list: body.collect(), ..Layer::one("", "") },
                    Layer { pick: VARIANT, tint: THIRD_DYE, list: pattern.collect(), ..Layer::one("", "") },
                ];
                slots = vec![(17, 8)];
            }
            "salmon" => {
                let sizes = ["salmon_small#main", "salmon#main", "salmon_large#main"];
                grown = vec![Layer { pick: VARIANT, list: sizes.map(|m| (m.into(), "entity/fish/salmon".into(), 0)).into(), ..Layer::one("", "") }];
                (start, slots) = ([1, 0, 0, 0], vec![(17, 1)]);
            }
            "pufferfish" => {
                let sizes = ["pufferfish_small#main", "pufferfish_medium#main", "pufferfish_big#main"];
                grown = vec![Layer { pick: VARIANT, list: sizes.map(|m| (m.into(), "entity/fish/pufferfish".into(), 0)).into(), ..Layer::one("", "") }];
                slots = vec![(17, 1)];
            }
            "shulker" => {
                let list = crate::fixtures::DYES.iter().map(|d| format!("entity/shulker/shulker_{}", d.0)).chain(["entity/shulker/shulker".to_string()]);
                grown = vec![Layer::each(VARIANT, "shulker", list)];
                (start, slots) = ([16, 0, 0, 0], vec![(18, 1)]);
            }
            "copper_golem" => {
                let stages = ["", "_exposed", "_weathered", "_oxidized"];
                grown = vec![
                    Layer::each(VARIANT, "copper_golem", stages.map(|n| format!("entity/copper_golem/copper_golem{n}"))),
                    Layer::each(VARIANT, "copper_golem", stages.map(|n| format!("entity/copper_golem/copper_golem_eyes{n}"))).shine(GLOWS),
                ];
                slots = vec![(16, 1)];
            }
            "villager" | "zombie_villager" => {
                let folder = format!("entity/{short}");
                let types = ["desert", "jungle", "plains", "savanna", "snow", "swamp", "taiga"];
                let jobs = ["", "armorer", "butcher", "cartographer", "cleric", "farmer", "fisherman", "fletcher", "leatherworker", "librarian", "mason", "nitwit", "shepherd", "toolsmith", "weaponsmith"];
                let file = |g: &str, n: &str| if n.is_empty() { String::new() } else { format!("{folder}/{g}/{n}") };
                grown.push(Layer::each(VARIANT, short, types.map(|t| file("type", t))));
                grown.push(Layer::each(SECOND, short, jobs.map(|t| file("profession", t))));
                grown.push(Layer::each(THIRD, short, ["stone", "iron", "gold", "emerald", "diamond"].map(|t| file("profession_level", t))).when(HAS_JOB));
                baby.push(Layer::each(VARIANT, &format!("{short}_baby"), types.map(|t| file("baby", t))));
                (start, slots) = ([2, 0, 0, 0], vec![(if short == "villager" { 19 } else { 20 }, 7)]);
            }
            "slime" => {
                grown.push(Layer::over("slime#outer", "entity/slime/slime").shine(SEE_THROUGH));
                slots = vec![(18, 9)];
            }
            "magma_cube" | "sulfur_cube" => slots = vec![(18, 9)],
            "phantom" => {
                grown.push(Layer::over("phantom#main", "entity/phantom/phantom_eyes").shine(GLOWS));
                slots = vec![(16, 9)];
            }
            "spider" | "cave_spider" => grown.push(Layer::over(&format!("{short}#main"), "entity/spider/spider_eyes").shine(GLOWS)),
            "enderman" => grown.push(Layer::over("enderman#main", "entity/enderman/enderman_eyes").shine(GLOWS)),
            "breeze" => grown.push(Layer::over("breeze#eyes", "entity/breeze/breeze_eyes").shine(GLOWS)),
            "drowned" => {
                grown.push(Layer::over("drowned#outer", "entity/zombie/drowned_outer_layer"));
                baby.push(Layer::over("drowned_baby#outer", "entity/zombie/drowned_outer_layer_baby"));
            }
            "stray" => grown.push(Layer::over("stray#outer", "entity/skeleton/stray_overlay")),
            "bogged" => {
                grown.push(Layer::over("bogged#outer", "entity/skeleton/bogged_overlay").when(UNSHEARED));
                slots = vec![(16, 12)];
            }
            "strider" => grown.push(Layer::over("strider#saddle", "entity/equipment/strider_saddle/saddle").when(SADDLED)),
            "player" | "mannequin" => {
                family = "Humanoid";
                let list = (0..SKINS).map(|i| skin(i)).map(|(t, slim)| (if slim { "player_slim#main" } else { "player#main" }.to_string(), t, 0));
                grown = vec![Layer { pick: SKIN, list: list.collect(), ..Layer::one("", "") }];
            }
            "armor_stand" => (family, grown) = ("Stand", vec![Layer::one("armor_stand", "entity/armorstand/armorstand")]),
            "arrow" | "spectral_arrow" => {
                stands = ARROW;
                grown = vec![Layer::one("arrow", if short == "arrow" { "entity/projectiles/arrow" } else { "entity/projectiles/arrow_spectral" })];
            }
            "trident" => (stands, grown) = (ARROW, vec![Layer::one("trident", "entity/trident/trident")]),
            "end_crystal" => grown = vec![Layer::one("end_crystal", "entity/end_crystal/end_crystal")],
            "ender_dragon" => (stands, grown) = (DRAGON, vec![Layer::one("ender_dragon", "entity/enderdragon/dragon"), Layer::over("ender_dragon#main", "entity/enderdragon/dragon_eyes").shine(GLOWS)]),
            "wither_skull" => (stands, grown) = (FLOATS, vec![Layer::one("wither_skull", "entity/wither/wither")]),
            "shulker_bullet" => (stands, grown) = (FLOATS, vec![Layer::one("shulker_bullet", "entity/shulker/spark")]),
            "llama_spit" => (stands, grown) = (FLOATS, vec![Layer::one("llama_spit", "entity/llama/llama_spit")]),
            "evoker_fangs" => grown = vec![Layer::one("evoker_fangs", "entity/illager/evoker_fangs")],
            "leash_knot" => (stands, grown) = (FLOATS, vec![Layer::one("leash_knot", "entity/lead_knot/lead_knot")]),
            "snowball" | "egg" | "ender_pearl" | "eye_of_ender" | "experience_bottle" | "splash_potion" | "lingering_potion" | "fireball" | "small_fireball" | "firework_rocket" | "ominous_item_spawner"
            | "dragon_fireball" | "wind_charge" | "breeze_wind_charge" => {
                stands = THROWN;
                let held = match short {
                    "eye_of_ender" => "ender_eye",
                    "fireball" | "small_fireball" | "dragon_fireball" => "fire_charge",
                    "breeze_wind_charge" => "wind_charge",
                    _ => short,
                };
                // Its item until it says another, in the variant and the second.
                let n = item(held).unwrap_or(0).to_be_bytes();
                start = [n[0], n[1], 0, 0];
            }
            _ if short.ends_with("_chest_boat") || short.ends_with("_chest_raft") => {
                stands = BOAT;
                let wood = &short[..short.len() - 11];
                grown = vec![Layer::one(&format!("chest_boat/{wood}"), &format!("entity/chest_boat/{wood}"))];
            }
            _ if short.ends_with("_boat") || short.ends_with("_raft") => {
                stands = BOAT;
                let wood = &short[..short.len() - 5];
                grown = vec![Layer::one(&format!("boat/{wood}"), &format!("entity/boat/{wood}"))];
            }
            _ if short.ends_with("minecart") => (stands, grown) = (MINECART, vec![Layer::one("minecart", "entity/minecart/minecart")]),
            _ => {}
        }
        if matches!(short, "horse" | "donkey" | "mule" | "zombie_horse" | "skeleton_horse" | "camel" | "camel_husk") {
            let model = if short == "camel_husk" { "camel" } else { short };
            grown.push(Layer::over(&format!("{model}#saddle"), &format!("entity/equipment/{short}_saddle/saddle")).when(SADDLED));
        }
        let mut out = vec![stands];
        out.extend_from_slice(&start);
        out.push(slots.len() as u8);
        out.extend(slots.iter().flat_map(|s| [s.0, s.1]));
        for list in [grown, baby] {
            out.push(list.len() as u8);
            for l in list {
                out.extend_from_slice(&[l.pick, l.tint, l.when, l.shine, l.list.len() as u8]);
                for (model, texture, item) in &l.list {
                    let m = if texture.is_empty() { None } else { self.model(all, assets, model, texture, family) };
                    out.extend_from_slice(&m.unwrap_or(0xFFFF).to_be_bytes());
                    out.extend_from_slice(&item.to_be_bytes());
                }
            }
        }
        out
    }

    /// Where a texture is in the image, for what is drawn without a model; nowhere is all zeros.
    pub fn picture(&mut self, assets: &Path, name: &str) -> [u16; 4] {
        self.texture(assets, name).map_or([0; 4], |p| p.map(|v| v as u16))
    }

    /// Armour on people, by what it is made of and where it is worn (head, chest, legs, feet): model
    /// numbers, 0xFFFF for none.
    pub fn armour(&mut self, all: &Value, assets: &Path) -> Vec<u16> {
        let mut out = Vec::new();
        for stuff in ARMOUR {
            for (layer, folder) in [("helmet", "humanoid"), ("chestplate", "humanoid"), ("leggings", "humanoid_leggings"), ("boots", "humanoid")] {
                let texture = format!("entity/equipment/{folder}/{stuff}");
                let there = assets.join(format!("textures/{texture}.png")).exists();
                let m = if there { self.model(all, assets, &format!("player#{layer}"), &texture, "Humanoid") } else { None };
                out.push(m.unwrap_or(0xFFFF));
            }
        }
        out
    }

    /// The models, for the pack.
    pub fn write(&self, pack: &mut Vec<u8>) {
        pack.extend_from_slice(&self.count.to_be_bytes());
        pack.extend_from_slice(&self.models);
        pack.extend_from_slice(&(WIDTH as u32).to_be_bytes());
        pack.extend_from_slice(&(self.height() as u32).to_be_bytes());
        println!("{} entity models, {} KiB; their textures {WIDTH}x{}", self.count, self.models.len() / 1024, self.height());
        if !self.missing.is_empty() {
            println!("entity models not found: {:?}", self.missing);
        }
    }
}

/// A model's parts, parents first.
fn flatten<'a>(part: &'a Value, name: &'a str, parent: u8, family: &str, out: &mut Vec<(&'a Value, u8, u8, &'a str)>) {
    let me = out.len() as u8;
    // The overlay parts some models hide: not part of the plain mob.
    let anim = match name {
        "head" | "head_parts" => HEAD,
        _ if family == "Stand" && (name == "body" || name.ends_with("_stick")) => BODY,
        "base_plate" => PLATE,
        _ if matches!(family, "Still" | "Spider" | "Frog" | "Bee" | "Parrot") => STILL,
        "right_hind_leg" | "left_front_leg" | "right_leg" => LEG,
        "left_hind_leg" | "right_front_leg" | "left_leg" => LEG_OPPOSITE,
        "right_arm" | "left_arm" if matches!(family, "Zombie" | "Drowned" | "ZombieVillager") => ARM_FORWARD,
        "body" if matches!(family, "Humanoid" | "Zombie" | "Skeleton" | "Drowned") => BODY,
        "right_arm" => ARM,
        "left_arm" => ARM_OPPOSITE,
        _ => STILL,
    };
    out.push((part, parent, anim, name));
    if let Some(children) = part["children"].as_object() {
        for (name, child) in children {
            // Chests and saddles hang on animals that carry them.
            if matches!(name.as_str(), "left_chest" | "right_chest" | "saddle") {
                continue;
            }
            flatten(child, name, me, family, out);
        }
    }
}

/// One side of a model: its corners in pixels and where they are in the texture, 0 to 1.
pub struct Side {
    pub pos: [[f64; 3]; 4],
    pub uv: [[f64; 2]; 4],
}

/// A model's sides as they stand, for pictures of items.
pub fn sides(all: &Value, layer: &str) -> Vec<Side> {
    fn walk(part: &Value, at: crate::fixtures::M, out: &mut Vec<Side>) {
        let pose: Vec<f64> = part["pose"].as_array().into_iter().flatten().filter_map(Value::as_f64).collect();
        let Ok(pose) = <[f64; 9]>::try_from(pose) else { return };
        let at = at.then(crate::fixtures::M::pose(&pose));
        for p in part["polygons"].as_array().into_iter().flatten().filter_map(Value::as_array) {
            let c: Vec<[f64; 5]> = p.iter().map(|c| std::array::from_fn(|i| c[i].as_f64().unwrap_or(0.0))).collect();
            if c.len() == 4 {
                out.push(Side { pos: std::array::from_fn(|k| at.point([c[k][0], c[k][1], c[k][2]])), uv: std::array::from_fn(|k| [c[k][3], c[k][4]]) });
            }
        }
        for child in part["children"].as_object().into_iter().flat_map(|c| c.values()) {
            walk(child, at, out);
        }
    }
    let mut out = Vec::new();
    if let Some(root) = all.get(format!("minecraft:{layer}")) {
        walk(root, crate::fixtures::M::HERE, &mut out);
    }
    out
}
