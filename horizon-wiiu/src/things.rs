//! Items and blocks as things in the world: in a hand, lying about, falling.

use crate::draw::{Draw, Img, Mode, Vertex};
use crate::math::Place;
use crate::pack::{Interface, Item, Models, Quad, Shape};
use crate::ui::letters;

/// Where an item is shown: which of its poses.
#[derive(Clone, Copy, PartialEq)]
pub enum Where {
    /// In the player's own view.
    Own,
    /// In somebody's hand.
    Hand,
    /// On the ground.
    Ground,
    /// The first two, on the left.
    OwnLeft,
    HandLeft,
    /// In a frame.
    Fixed,
    /// As it is made.
    Plain,
}

/// Minecraft's two lamps over things (Lighting), and how bright a side that looks along `n` is.
pub fn lamps(n: [f32; 3]) -> f32 {
    let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1.0e-6);
    let lamp = |l: [f32; 3]| ((n[0] * l[0] + n[1] * l[1] + n[2] * l[2]) / length).max(0.0);
    (0.4 + 0.6 * (lamp([0.1617, 0.8085, -0.5659]) + lamp([-0.1617, 0.8085, 0.5659]))).min(1.0)
}

pub fn lit(light: [f32; 3], shade: f32) -> [u8; 4] {
    let c = light.map(|l| (l * shade).clamp(0.0, 1.0) * 255.0);
    [c[0] as u8, c[1] as u8, c[2] as u8, 255]
}

/// ItemTransform.apply, about the model's middle.
fn posed(p: &[f32; 9]) -> Place {
    Place::all(&[
        Place::moved(p[3] / 16.0, p[4] / 16.0, p[5] / 16.0),
        Place::turned(0, p[0]),
        Place::turned(1, p[1]),
        Place::turned(2, p[2]),
        Place::scaled(p[6], p[7], p[8]),
        Place::moved(-0.5, -0.5, -0.5),
    ])
}

/// Put to an item's number: it is enchanted.
pub const GLINT: i32 = 1 << 20;

/// How the sheen on enchanted things comes and goes along them, 0 to 1 (a wave that moves).
fn sheen(along: f32, age: f32) -> f32 {
    let t = (along * 0.11 + age * 0.022).fract();
    (1.0 - (t * 2.0 - 1.0).abs() * 3.0).max(0.0)
}

/// Where the moving textures are: layers on from their own.
pub type Moving = [f32; crate::terrain::MOVING];

/// Draws an item at `place`. `turn` takes its directions to the world's, where the lamps are.
#[allow(clippy::too_many_arguments)]
pub fn item(draw: &mut Draw, items: &[Item], atlas: &Interface, models: &Models, moving: &Moving, id: i32, at: Where, place: &Place, turn: &Place, light: [f32; 3]) {
    let (id, shines) = (id & (GLINT - 1), id & GLINT != 0);
    let Some(item) = usize::try_from(id).ok().and_then(|i| items.get(i)) else { return };
    let flat_item = matches!(item.shape, Shape::Flat(_));
    let place = place.mul(&match at {
        Where::Fixed if flat_item => posed(&[0.0, 180.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0]),
        Where::Fixed => posed(&[0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.5, 0.5, 0.5]),
        Where::Plain => Place::moved(-0.5, -0.5, -0.5),
        _ => posed(&item.poses[at as usize]),
    });
    match &item.shape {
        Shape::Block(quads) => {
            block_sides(draw, quads.iter().map(|(q, t)| (q, *t)), models, moving, &place, turn, light);
        }
        Shape::Body(list, own) => {
            let place = place.mul(own);
            for (m, tint) in list {
                let light = std::array::from_fn(|i| light[i] * f32::from(tint[i]) / 255.0);
                crate::entities::bare_turned(models, *m, &place, turn, light, draw);
            }
        }
        Shape::Flat(mask) => {
            flat(draw, mask, atlas, id as u32, &place, turn, light);
            if shines {
                // Bands of light running over the picture, front and back.
                let per_row = atlas.width / 32;
                let (u0, v0) = ((id as u32 % per_row * 32) as f32, (atlas.icons_y + id as u32 / per_row * 32) as f32);
                let age = draw.age();
                for z in [7.45 / 16.0, 8.55 / 16.0] {
                    for n in 0..8 {
                        let (a, b) = (n as f32 * 2.0, n as f32 * 2.0 + 2.0);
                        let at = |x: f32, y: f32| {
                            let s = sheen(x + y, age);
                            let c = [(64.0 * s) as u8, (33.0 * s) as u8, (110.0 * s) as u8, 255];
                            Vertex::of(place.point([x / 16.0, 1.0 - y / 16.0, z]), u0 + x * 2.0, v0 + y * 2.0, c)
                        };
                        for m in 0..4 {
                            let (c, d) = (m as f32 * 4.0, m as f32 * 4.0 + 4.0);
                            let q = [at(a, d), at(b, d), at(b, c), at(a, c)];
                            draw.quad(Img::Atlas, Mode::Glint, q);
                        }
                    }
                }
            }
        }
    }
}

/// How bright the sides of something at `place` are that look up, down, east, west, south and north.
fn shades(place: &Place, turn: &Place) -> [f32; 6] {
    const WAYS: [[f32; 3]; 3] = [[0.0, 1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]];
    let mut out = [0.0; 6];
    for (i, w) in WAYS.iter().enumerate() {
        let n = turn.way(place.way(*w));
        (out[i * 2], out[i * 2 + 1]) = (lamps(n), lamps(n.map(|v| -v)));
    }
    out
}

/// Sides of a block's model, with their tints, at `place`.
#[allow(clippy::too_many_arguments)]
pub fn block_sides<'a>(draw: &mut Draw, quads: impl Iterator<Item = (&'a Quad, [u8; 3])>, models: &Models, moving: &Moving, place: &Place, turn: &Place, light: [f32; 3]) {
    let shades = shades(place, turn);
    for (q, tint) in quads {
        let l = shades[q.dir as usize % 6] / 255.0;
        let c = lit(std::array::from_fn(|i| light[i] * f32::from(tint[i])), l);
        let m = models.moving[q.layer as usize] as usize;
        let layer = q.layer.wrapping_add(moving.get(m).map_or(0, |m| *m as i16 as u16));
        let v = std::array::from_fn(|i| Vertex {
            pos: place.point(q.pos[i].map(|v| f32::from(v) * (1.0 / 128.0) - 1.0)),
            uv: q.uv[i].map(|t| u16::from(t) * 32),
            layer,
            spare: 0,
            color: c,
        });
        draw.quad(Img::Blocks, if q.translucent { Mode::Blend } else { Mode::Solid }, v);
    }
}

/// A picture a pixel thick (ItemModelGenerator): its front and back, and a side wherever a pixel ends.
fn flat(draw: &mut Draw, mask: &[u16; 16], atlas: &Interface, id: u32, place: &Place, turn: &Place, light: [f32; 3]) {
    let per_row = atlas.width / 32;
    let (u0, v0) = ((id % per_row * 32) as f32, (atlas.icons_y + id / per_row * 32) as f32);
    let (back, front) = (7.5 / 16.0, 8.5 / 16.0);
    let colors = shades(place, turn).map(|s| lit(light, s));
    let mut side = |p: [[f32; 3]; 4], uv: [[f32; 2]; 4], way: usize| {
        let c = colors[way];
        let v = std::array::from_fn(|i| Vertex::of(place.point(p[i]), u0 + uv[i][0] * 2.0, v0 + uv[i][1] * 2.0, c));
        draw.quad(Img::Atlas, Mode::Solid, v);
    };
    let whole = [[0.05, 15.95], [15.95, 15.95], [15.95, 0.05], [0.05, 0.05]];
    side([[0.0, 0.0, front], [1.0, 0.0, front], [1.0, 1.0, front], [0.0, 1.0, front]], whole, 4);
    side([[0.0, 0.0, back], [1.0, 0.0, back], [1.0, 1.0, back], [0.0, 1.0, back]], whole, 5);
    let there = |x: i32, y: i32| (0..16).contains(&x) && (0..16).contains(&y) && mask[y as usize] >> x & 1 != 0;
    // Along each line between pixels, runs where one side has a pixel and the other doesn't.
    for line in 0..16 {
        for (dx, dy) in [(0, -1), (0, 1), (-1, 0), (1, 0)] {
            let mut k = 0;
            while k < 16 {
                let (x, y) = if dx == 0 { (k, line) } else { (line, k) };
                if !there(x, y) || there(x + dx, y + dy) {
                    k += 1;
                    continue;
                }
                let start = k;
                while k < 16 {
                    let (x, y) = if dx == 0 { (k, line) } else { (line, k) };
                    if !there(x, y) || there(x + dx, y + dy) {
                        break;
                    }
                    k += 1;
                }
                let (a, b, mid) = (start as f32, k as f32, line as f32 + 0.5);
                if dx == 0 {
                    let y = 1.0 - (line + i32::from(dy > 0)) as f32 / 16.0;
                    let p = [[a / 16.0, y, back], [b / 16.0, y, back], [b / 16.0, y, front], [a / 16.0, y, front]];
                    side(p, [[a, mid], [b, mid], [b, mid], [a, mid]], usize::from(dy > 0));
                } else {
                    let x = (line + i32::from(dx > 0)) as f32 / 16.0;
                    let p = [[x, 1.0 - a / 16.0, back], [x, 1.0 - b / 16.0, back], [x, 1.0 - b / 16.0, front], [x, 1.0 - a / 16.0, front]];
                    side(p, [[mid, a], [mid, b], [mid, b], [mid, a]], if dx > 0 { 2 } else { 3 });
                }
            }
        }
    }
}

fn glyph(atlas: &Interface, c: char) -> Option<&crate::pack::Glyph> {
    atlas.glyphs.get(&c).or_else(|| atlas.glyphs.get(&'?'))
}

/// How wide a line is, in the font's pixels.
pub fn width(atlas: &Interface, text: &str) -> f32 {
    letters(text).filter_map(|(c, s)| Some(f32::from(glyph(atlas, c)?.advance) + f32::from(u8::from(s.bold)))).sum()
}

pub fn scaled(a: u8, b: u8) -> u8 {
    (u16::from(a) * u16::from(b) / 255) as u8
}

/// Text split at its line ends, and at spaces where it is wider than `most`.
pub fn wrap(atlas: &Interface, text: &str, most: f32) -> Vec<String> {
    let mut out = Vec::new();
    for paragraph in text.split('\n') {
        if width(atlas, paragraph) <= most {
            out.push(paragraph.to_string());
            continue;
        }
        let mut line = String::new();
        for word in paragraph.split_inclusive(' ') {
            if !line.is_empty() && width(atlas, &line) + width(atlas, word.trim_end()) > most {
                // The next line starts with the styles this one ended with.
                let codes = codes(&line);
                out.push(std::mem::replace(&mut line, codes));
            }
            line += word;
        }
        out.push(line);
    }
    out
}

/// The formatting in force at a line's end.
fn codes(line: &str) -> String {
    let mut out = String::new();
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        if c != '§' {
            continue;
        }
        let Some(code) = chars.next() else { break };
        if code == '#' || code == 'r' || code.is_ascii_hexdigit() {
            out.clear();
        }
        out.extend(['§', code]);
        if code == '#' {
            out.extend(chars.by_ref().take(6));
        }
    }
    out
}

/// A plain rectangle of the world: left, top, right, bottom at `place`.
pub fn patch(draw: &mut Draw, atlas: &Interface, place: &Place, [x0, y0, x1, y1]: [f32; 4], color: [u8; 4], mode: Mode) {
    let Some(s) = atlas.sprites.get("white") else { return };
    let (u, v) = (f32::from(s.at[0]) + 2.0, f32::from(s.at[1]) + 2.0);
    let at = |x: f32, y: f32| Vertex::of(place.point([x, y, 0.0]), u, v, color);
    draw.quad(Img::Atlas, mode, [at(x0, y0), at(x0, y1), at(x1, y1), at(x1, y0)]);
}

/// A line of text in the world: pixels right and down at `place`, as the canvas draws it on the
/// screen. `own`: whether its parts may have colours of their own.
#[allow(clippy::too_many_arguments)]
pub fn words(draw: &mut Draw, atlas: &Interface, text: &str, place: &Place, x: f32, y: f32, color: [u8; 4], light: [u8; 3], own: bool, mode: Mode, age: f32) {
    let mut at = x;
    for (i, (c, s)) in letters(text).enumerate() {
        let c = if s.scrambled && c != ' ' { char::from(b'A' + ((age as u32 ^ (i as u32).wrapping_mul(0x9E37_79B9)).wrapping_mul(2_654_435_761) >> 16) as u8 % 26) } else { c };
        let Some(g) = glyph(atlas, c) else { continue };
        let rgb = s.color.filter(|_| own).unwrap_or([color[0], color[1], color[2]]);
        let ink = [scaled(rgb[0], light[0]), scaled(rgb[1], light[1]), scaled(rgb[2], light[2]), color[3]];
        let k = f32::from(g.tall) / f32::from(g.cell[1]);
        let (w, h, top) = (f32::from(g.cell[0]) * k, f32::from(g.tall), y + 7.0 - f32::from(g.ascent));
        if c != ' ' {
            let [u, v] = g.at.map(f32::from);
            let (gw, gh) = (f32::from(g.cell[0]), f32::from(g.cell[1]));
            for step in 0..=u8::from(s.bold) {
                let x = at + f32::from(step);
                let (over, under) = if s.italic { (1.0 - 0.25 * (top - y), 1.0 - 0.25 * (top - y + h)) } else { (0.0, 0.0) };
                let p = |x: f32, y: f32, u: f32, v: f32| Vertex::of(place.point([x, y, 0.0]), u, v, ink);
                draw.quad(Img::Atlas, mode, [p(x + over, top, u, v), p(x + under, top + h, u, v + gh), p(x + w + under, top + h, u + gw, v + gh), p(x + w + over, top, u + gw, v)]);
            }
        }
        let on = f32::from(g.advance) + f32::from(u8::from(s.bold));
        for (is, y) in [(s.struck, y + 3.5), (s.underlined, y + 8.0)] {
            if is {
                patch(draw, atlas, place, [at - 1.0, y, at + on, y + 1.0], ink, mode);
            }
        }
        at += on;
    }
}
