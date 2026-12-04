//! Players' skins: the game's own by their UUID, or the one their profile names, fetched from
//! Mojang's texture server and put in the entities' image where room was left for it.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

/// How many skins there is room for, and the game's own before them (slim, then wide).
pub const ROOM: usize = 48;
const OWN: u16 = 18;
const HOST: &str = "textures.minecraft.net";
const SIDE: usize = 64;

/// DefaultPlayerSkin.get.
pub fn default(uuid: u128) -> u16 {
    let both = ((uuid >> 64) as u64) ^ uuid as u64;
    (((both >> 32) as i32) ^ both as i32).rem_euclid(i32::from(OWN)) as u16
}

/// Who wears what: the game's own until a fetched one is there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Skin {
    own: u16,
    fetched: Option<(u8, bool)>,
}

impl Skin {
    pub fn of(uuid: u128, textures: Option<&str>) -> Skin {
        Skin { own: default(uuid), fetched: textures.and_then(want) }
    }

    /// Its number among the models made for every skin.
    pub fn number(self) -> u16 {
        match self.fetched {
            Some((slot, slim)) if READY[slot as usize / 32].load(Ordering::Acquire) >> (slot % 32) & 1 != 0 => OWN + u16::from(slot) + if slim { ROOM as u16 } else { 0 },
            _ => self.own,
        }
    }
}

static READY: [AtomicU32; ROOM.div_ceil(32)] = [AtomicU32::new(0), AtomicU32::new(0)];
static ASK: OnceLock<Mutex<Asked>> = OnceLock::new();

struct Asked {
    slots: HashMap<String, u8>,
    tx: Sender<(u8, String)>,
}

/// A fetched skin's place among the others and its 64 × 64 pixels, to be put in the image.
pub type Fetched = (u8, Vec<u8>);

/// Starts the thread that fetches; what it gets comes back here.
pub fn start() -> Receiver<Fetched> {
    let (tx, jobs) = mpsc::channel::<(u8, String)>();
    let (out, fetched) = mpsc::channel();
    let _ = ASK.set(Mutex::new(Asked { slots: HashMap::new(), tx }));
    let _ = std::thread::Builder::new().name("skins".into()).spawn(move || {
        crate::sys::place(crate::sys::Core::Workers, 24);
        for (slot, path) in jobs {
            // Wi-Fi isn't there for every one of them at the first try.
            let mut got = fetch(&path);
            for wait in [1, 3, 6] {
                if got.is_ok() {
                    break;
                }
                std::thread::sleep(Duration::from_secs(wait));
                got = fetch(&path);
            }
            let _work = crate::sys::work();
            match got.and_then(|png| decode(&png)) {
                Ok(pixels) => {
                    let _ = out.send((slot, pixels));
                }
                Err(e) => crate::say!("no skin {path}: {e}"),
            }
        }
    });
    fetched
}

/// The skin is in the image: everybody may wear it.
pub fn arrived(slot: u8) {
    READY[slot as usize / 32].fetch_or(1 << (slot % 32), Ordering::Release);
}

/// The room for the skin a profile's `textures` name (asked for, if new), and whether it is slim.
fn want(textures: &str) -> Option<(u8, bool)> {
    let v: serde_json::Value = serde_json::from_slice(&base64(textures)?).ok()?;
    let skin = &v["textures"]["SKIN"];
    let path = skin["url"].as_str()?.split_once("://")?.1.strip_prefix(HOST)?.to_string();
    let slim = skin["metadata"]["model"] == "slim";
    let mut asked = ASK.get()?.lock().ok()?;
    if let Some(slot) = asked.slots.get(&path) {
        return Some((*slot, slim));
    }
    let slot = u8::try_from(asked.slots.len()).ok().filter(|s| usize::from(*s) < ROOM)?;
    asked.tx.send((slot, path.clone())).ok()?;
    asked.slots.insert(path, slot);
    Some((slot, slim))
}

pub fn base64(text: &str) -> Option<Vec<u8>> {
    let (mut out, mut bits, mut n) = (Vec::with_capacity(text.len() * 3 / 4), 0u32, 0);
    for b in text.bytes() {
        let v = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' | b'\n' | b'\r' => continue,
            _ => return None,
        };
        (bits, n) = (bits << 6 | u32::from(v), n + 6);
        if n >= 8 {
            n -= 8;
            out.push((bits >> n) as u8);
        }
    }
    Some(out)
}

fn fetch(path: &str) -> Result<Vec<u8>, String> {
    let words = |e: std::io::Error| e.to_string();
    let addr = std::net::ToSocketAddrs::to_socket_addrs(&(HOST, 80)).map_err(words)?.next().ok_or("no address")?;
    let mut c = std::net::TcpStream::connect_timeout(&addr, Duration::from_secs(10)).map_err(words)?;
    // (There are no read timeouts on this system; only this thread waits.)
    c.write_all(format!("GET {path} HTTP/1.0\r\nHost: {HOST}\r\nConnection: close\r\n\r\n").as_bytes()).map_err(words)?;
    let mut all = Vec::new();
    c.take(1 << 20).read_to_end(&mut all).map_err(words)?;
    let head = all.windows(4).position(|w| w == b"\r\n\r\n").ok_or("no answer")?;
    let status = all.split(|b| *b == b' ').nth(1).unwrap_or_default().to_vec();
    if status != b"200" {
        return Err(format!("answer {}", String::from_utf8_lossy(&status)));
    }
    Ok(all.split_off(head + 4))
}

/// Any PNG of 8 bits a channel as RGBA, with its width.
pub fn png(bytes: &[u8]) -> Result<(Vec<u8>, usize), String> {
    let mut d = ::png::Decoder::new(std::io::Cursor::new(bytes));
    d.set_transformations(::png::Transformations::normalize_to_color8() | ::png::Transformations::ALPHA);
    let mut reader = d.read_info().map_err(|e| e.to_string())?;
    if reader.info().width > 1024 || reader.info().height > 1024 {
        return Err("too big a picture".into());
    }
    let mut px = vec![0; reader.output_buffer_size().ok_or("too big a picture")?];
    let info = reader.next_frame(&mut px).map_err(|e| e.to_string())?;
    let px = match info.color_type {
        ::png::ColorType::Rgba => px,
        ::png::ColorType::GrayscaleAlpha => px.chunks_exact(2).flat_map(|p| [p[0], p[0], p[0], p[1]]).collect(),
        _ => return Err("strange colours".into()),
    };
    Ok((px, info.width as usize))
}

/// SkinTextureDownloader.processLegacySkin: the old half-height skins get their left arm and leg from
/// the right ones, and what is under the hat and jacket is never clear.
fn decode(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let (px, w) = png(bytes)?;
    let h = px.len() / 4 / w.max(1);
    if w != SIDE || !matches!(h, 32 | 64) {
        return Err(format!("a skin {w} by {h}"));
    }
    let mut out = px;
    out.resize(SIDE * SIDE * 4, 0);
    if h == 32 {
        for (x, y, dx, dy, w, h) in [
            (4, 16, 16, 32, 4, 4), (8, 16, 16, 32, 4, 4), (0, 20, 24, 32, 4, 12), (4, 20, 16, 32, 4, 12), (8, 20, 8, 32, 4, 12), (12, 20, 16, 32, 4, 12),
            (44, 16, -8, 32, 4, 4), (48, 16, -8, 32, 4, 4), (40, 20, 0, 32, 4, 12), (44, 20, -8, 32, 4, 12), (48, 20, -16, 32, 4, 12), (52, 20, -8, 32, 4, 12i32),
        ] {
            for j in 0..h {
                for i in 0..w {
                    let from = (((y + j) * 64 + x + i) * 4) as usize;
                    let to = (((y + dy + j) * 64 + x + dx + w - 1 - i) * 4) as usize;
                    let p: [u8; 4] = out[from..from + 4].try_into().unwrap();
                    out[to..to + 4].copy_from_slice(&p);
                }
            }
        }
    }
    // doNotchTransparencyHack: old skins without a hat fill its place, which then isn't one.
    let hat = || (0..32).flat_map(|y| (32..64).map(move |x| (y * SIDE + x) * 4 + 3));
    if h == 32 && hat().all(|i| out[i] >= 128) {
        hat().for_each(|i| out[i] = 0);
    }
    for (x0, y0, x1, y1) in [(0, 0, 32, 16), (0, 16, 64, 32), (16, 48, 48, 64)] {
        for y in y0..y1 {
            for x in x0..x1 {
                out[(y * SIDE + x) * 4 + 3] = 255;
            }
        }
    }
    Ok(out)
}
