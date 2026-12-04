//! Item slots and the screens that show them, as Java lays them out: the player's inventory, the
//! creative one, and whatever the server opens. What a click does shows at once (`clicks.rs`); the
//! server has the last word.

use std::sync::Arc;
use std::time::Instant;

use horizon_protocol::item::{Component, Stack, component};
use horizon_protocol::packets::play;

use crate::clicks::{self, Clicks, Input, OUTSIDE};
use crate::pack::{Item, Tab, TabKind};
use crate::station::{self, Cuts, Pressed, Station};
use crate::text::{Words, rich, roman};
use crate::ui::{self, Canvas, HEIGHT, INK, WHITE, WIDTH};

pub type Slot = Option<Arc<Stack>>;

fn slot(stack: &Option<Stack>) -> Slot {
    stack.as_ref().filter(|s| s.count > 0).map(|s| Arc::new(s.clone()))
}

/// What the canvas needs to know of a stack.
pub fn seen(s: &Stack) -> ui::Stack {
    let glint = matches!(s.component(component::ENCHANTMENTS), Some(Component::Enchantments(e)) if !e.is_empty())
        || matches!(s.component(component::ENCHANTMENT_GLINT_OVERRIDE), Some(Component::Bool(true)));
    ui::Stack { item: s.item, count: s.count, worn: s.damage(), glint }
}

/// What names and words screens need.
pub struct Names<'a> {
    pub items: &'a [String],
    pub uses: &'a [crate::pack::Item],
    pub words: &'a Words,
    /// The server's enchantments, in order.
    pub enchantments: &'a [String],
    pub effects: &'a [String],
    /// The player's levels, and whether they don't matter.
    pub level: i32,
    pub creative: bool,
}

impl Names<'_> {
    pub fn name(&self, s: &Stack) -> String {
        match s.component(component::CUSTOM_NAME).or_else(|| s.component(component::ITEM_NAME)) {
            Some(Component::Text(t)) => {
                let italic = if s.component(component::CUSTOM_NAME).is_some() { "§o" } else { "" };
                format!("{italic}{}", rich(t, self.words))
            }
            _ => {
                let enchanted = matches!(s.component(component::ENCHANTMENTS), Some(Component::Enchantments(e)) if !e.is_empty());
                // ItemStack.getRarity: enchantments make common things rare, and rare ones epic.
                let color = match (self.uses.get(s.item as usize).map_or('f', |u| u.color), enchanted) {
                    ('b', true) => 'd',
                    (c, true) if c != 'd' => 'b',
                    (c, _) => c,
                };
                format!("§{color}{}", self.items.get(s.item as usize).map_or("?", |n| n))
            }
        }
    }

    /// The box over an item.
    fn lines(&self, s: &Stack) -> Vec<String> {
        let mut out = vec![self.name(s)];
        for c in [component::ENCHANTMENTS, component::STORED_ENCHANTMENTS] {
            if let Some(Component::Enchantments(list)) = s.component(c) {
                for (id, level) in list {
                    let key = self.enchantments.get(*id as usize).map(|n| format!("enchantment.{}", n.replace(':', ".")));
                    let name = key.and_then(|k| self.words.get(&k).cloned()).unwrap_or_else(|| "Enchantment".into());
                    out.push(format!("§7{name} {}", roman(*level)));
                }
            }
        }
        if let Some(Component::Lore(lines)) = s.component(component::LORE) {
            out.extend(lines.iter().map(|l| format!("§5§o{}", rich(l, self.words))));
        }
        if let Some(u) = self.uses.get(s.item as usize) {
            out.extend(u.says.iter().cloned());
        }
        out
    }
}

/// The player's own slots, as container 0 numbers them: result and crafting 0..5, armour 5..9,
/// inventory 9..36, hotbar 36..45, off hand 45.
pub const HOTBAR: usize = 36;
pub const OFF_HAND: usize = 45;

/// The kinds of screen, by `minecraft:menu`'s numbers.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Own,
    Rows(usize),
    Grid,
    Crafter,
    Anvil,
    Beacon,
    Furnace(&'static str),
    Brewing,
    Crafting,
    Enchanting,
    Grindstone,
    Hopper,
    Loom,
    Merchant,
    Shulker,
    Smithing,
    Cartography,
    Stonecutter,
    /// A horse or the like, with so many columns of chest.
    Mount(usize),
}

impl Kind {
    fn of(menu: i32) -> Kind {
        match menu {
            0..6 => Kind::Rows(menu as usize + 1),
            6 => Kind::Grid,
            7 => Kind::Crafter,
            8 => Kind::Anvil,
            9 => Kind::Beacon,
            10 => Kind::Furnace("blast_furnace"),
            11 => Kind::Brewing,
            12 => Kind::Crafting,
            13 => Kind::Enchanting,
            14 => Kind::Furnace("furnace"),
            15 => Kind::Grindstone,
            16 => Kind::Hopper,
            18 => Kind::Loom,
            19 => Kind::Merchant,
            20 => Kind::Shulker,
            21 => Kind::Smithing,
            22 => Kind::Furnace("smoker"),
            23 => Kind::Cartography,
            24 => Kind::Stonecutter,
            _ => Kind::Rows(3),
        }
    }

    /// Its picture, how big it is, where the slots of its own are, and where the player's start.
    fn layout(self) -> (&'static str, (f32, f32), Vec<(f32, f32)>, (f32, f32)) {
        let grid = |x: f32, y: f32, w: usize, h: usize| -> Vec<(f32, f32)> { (0..w * h).map(|i| (x + (i % w) as f32 * 18.0, y + (i / w) as f32 * 18.0)).collect() };
        let usual = (176.0, 166.0);
        let mine = (8.0, 84.0);
        match self {
            Kind::Own => {
                let mut s = vec![(154.0, 28.0)];
                s.extend(grid(98.0, 18.0, 2, 2));
                s.extend(grid(8.0, 8.0, 1, 4));
                ("container/inventory", usual, s, mine)
            }
            Kind::Rows(n) => ("container/generic_54", (176.0, 114.0 + n as f32 * 18.0), grid(8.0, 18.0, 9, n), (8.0, 31.0 + n as f32 * 18.0)),
            Kind::Grid => ("container/dispenser", usual, grid(62.0, 17.0, 3, 3), mine),
            Kind::Crafter => {
                let s = grid(26.0, 17.0, 3, 3);
                ("container/crafter", usual, s, mine)
            }
            Kind::Anvil => ("container/anvil", usual, vec![(27.0, 47.0), (76.0, 47.0), (134.0, 47.0)], mine),
            Kind::Beacon => ("container/beacon", (230.0, 219.0), vec![(136.0, 110.0)], (36.0, 137.0)),
            Kind::Furnace(name) => {
                let picture = match name {
                    "furnace" => "container/furnace",
                    "smoker" => "container/smoker",
                    _ => "container/blast_furnace",
                };
                (picture, usual, vec![(56.0, 17.0), (56.0, 53.0), (116.0, 35.0)], mine)
            }
            Kind::Brewing => ("container/brewing_stand", usual, vec![(56.0, 51.0), (79.0, 58.0), (102.0, 51.0), (79.0, 17.0), (17.0, 17.0)], mine),
            Kind::Crafting => {
                let mut s = vec![(124.0, 35.0)];
                s.extend(grid(30.0, 17.0, 3, 3));
                ("container/crafting_table", usual, s, mine)
            }
            Kind::Enchanting => ("container/enchanting_table", usual, vec![(15.0, 47.0), (35.0, 47.0)], mine),
            Kind::Grindstone => ("container/grindstone", usual, vec![(49.0, 19.0), (49.0, 40.0), (129.0, 34.0)], mine),
            Kind::Hopper => ("container/hopper", (176.0, 133.0), grid(44.0, 20.0, 5, 1), (8.0, 51.0)),
            Kind::Loom => ("container/loom", usual, vec![(13.0, 26.0), (33.0, 26.0), (23.0, 45.0), (143.0, 57.0)], mine),
            Kind::Merchant => ("container/villager", (276.0, 166.0), vec![(136.0, 37.0), (162.0, 37.0), (220.0, 37.0)], (108.0, 84.0)),
            Kind::Shulker => ("container/shulker_box", (176.0, 167.0), grid(8.0, 18.0, 9, 3), mine),
            Kind::Smithing => ("container/smithing", usual, vec![(8.0, 48.0), (26.0, 48.0), (44.0, 48.0), (98.0, 48.0)], mine),
            Kind::Cartography => ("container/cartography_table", usual, vec![(15.0, 15.0), (15.0, 52.0), (145.0, 39.0)], mine),
            Kind::Mount(n) => {
                let mut s = vec![(8.0, 18.0), (8.0, 36.0)];
                s.extend(grid(80.0, 18.0, n, 3));
                ("container/horse", usual, s, mine)
            }
            Kind::Stonecutter => ("container/stonecutter", usual, vec![(20.0, 33.0), (143.0, 33.0)], mine),
        }
    }
}

pub struct Menu {
    pub id: i32,
    kind: Kind,
    /// The server's count of changes, sent back with each click.
    state: i32,
    title: String,
    pub slots: Vec<Slot>,
    places: Vec<(f32, f32)>,
    size: (f32, f32),
    picture: &'static str,
    /// Numbers the server sends along: how far a furnace is, what enchanting costs.
    pub data: [i32; 12],
    pub state_of: station::State,
}

impl Menu {
    fn new(id: i32, kind: Kind, title: String) -> Menu {
        let (picture, size, mut places, (x, y)) = kind.layout();
        places.extend((0..27).map(|i| (x + (i % 9) as f32 * 18.0, y + (i / 9) as f32 * 18.0)));
        places.extend((0..9).map(|i| (x + i as f32 * 18.0, y + 58.0)));
        if kind == Kind::Own {
            places.push((77.0, 62.0));
        }
        if kind == Kind::Crafter {
            places.push((134.0, 35.0));
        }
        Menu { id, kind, state: 0, title, slots: vec![None; places.len()], places, size, picture, data: if kind == Kind::Loom || kind == Kind::Stonecutter { [-1; 12] } else { [0; 12] }, state_of: station::State::default() }
    }

    pub fn station(&self) -> Option<Station> {
        Some(match self.kind {
            Kind::Enchanting => Station::Enchanting,
            Kind::Stonecutter => Station::Stonecutter,
            Kind::Loom => Station::Loom,
            Kind::Merchant => Station::Merchant,
            Kind::Beacon => Station::Beacon,
            Kind::Anvil => Station::Anvil,
            _ => return None,
        })
    }

    fn corner(&self) -> (f32, f32) {
        (((WIDTH - self.size.0) / 2.0).floor(), ((HEIGHT - self.size.1) / 2.0).floor())
    }
}

/// What a press does to the slot under the cursor.
#[derive(Clone, Copy, PartialEq)]
pub enum Click {
    /// Take or put the stack.
    Whole,
    /// Take half or put one.
    Half,
    /// Send it to the other part of the screen.
    Quick,
    /// Out into the world: what is held, or what lies there.
    Drop,
}

/// How close together two presses are one double press.
const DOUBLE_MS: u128 = 300;

/// The creative inventory: what is on it is made here, not by the server.
struct Creative {
    tab: usize,
    /// The first row shown.
    row: usize,
    search: String,
    /// The cursor: 0..45 the items, 45..54 the hotbar, 54 the slot that destroys.
    at: usize,
}

pub struct Screens {
    own: Menu,
    other: Option<Menu>,
    showing_own: bool,
    creative: Option<Creative>,
    /// Creative's last tab and search, kept between openings.
    last_tab: usize,
    carried: Slot,
    /// Which slot, or after them which button.
    cursor: usize,
    pub tabs: Vec<Tab>,
    items: Arc<Vec<Item>>,
    cuts: Cuts,
    /// Items' names.
    names: Arc<Vec<String>>,
    /// A name is to be typed, starting from this.
    pub asks: Option<String>,
    /// The player's inventory was opened from the creative one.
    from_creative: bool,
    /// Where the left stick has moved the pointer, until it is let go.
    pointer: Option<(f32, f32)>,
    /// The slot last taken from, and when.
    last: Option<(usize, Instant)>,
    /// A finger or the stylus: where it is, the slot it came down on, and whether it took from it.
    finger: Option<((f32, f32), Option<usize>, bool)>,
}

impl Screens {
    pub fn new(tabs: Vec<Tab>, items: Arc<Vec<Item>>, names: Arc<Vec<String>>) -> Screens {
        Screens { own: Menu::new(0, Kind::Own, String::new()), other: None, showing_own: false, creative: None, last_tab: 0, carried: None, cursor: HOTBAR, tabs, items, cuts: Vec::new(), names, asks: None, from_creative: false, pointer: None, last: None, finger: None }
    }

    /// Forgets everything (a connection is over).
    pub fn clear(&mut self) {
        let tabs = std::mem::take(&mut self.tabs);
        *self = Screens::new(tabs, self.items.clone(), self.names.clone());
    }

    pub fn is_open(&self) -> bool {
        self.showing_own || self.other.is_some() || self.creative.is_some()
    }

    pub fn slot(&self, i: usize) -> Option<&Stack> {
        self.own.slots.get(i)?.as_deref()
    }

    /// Takes what the server says about slots and screens.
    pub fn packet(&mut self, p: play::Clientbound, words: &Words) {
        match p {
            play::Clientbound::ContainerSetContent(p) => {
                let slots: Vec<Slot> = p.items.iter().map(slot).collect();
                let m = if p.container == 0 { Some(&mut self.own) } else { self.other.as_mut().filter(|m| m.id == p.container) };
                if let Some(m) = m {
                    m.state = p.state;
                    for (to, from) in m.slots.iter_mut().zip(slots) {
                        *to = from;
                    }
                }
                self.share(p.container == 0);
                if self.creative.is_none() {
                    self.carried = slot(&p.carried);
                }
            }
            play::Clientbound::ContainerSetSlot(p) => {
                let menu = if p.container == 0 { Some(&mut self.own) } else { self.other.as_mut().filter(|m| m.id == p.container) };
                if let Some(m) = menu {
                    m.state = p.state;
                    if let Some(s) = m.slots.get_mut(p.slot as usize) {
                        *s = slot(&p.item);
                    }
                    if m.kind == Kind::Anvil && p.slot == 0 {
                        m.state_of.name = slot(&p.item).map(|s| crate::ui::bare(&name_of(&s, &self.items, words))).unwrap_or_default();
                    }
                }
                self.share(p.container == 0);
            }
            play::Clientbound::ContainerSetData(p) => {
                if let Some(d) = self.other.as_mut().filter(|m| m.id == p.container).and_then(|m| m.data.get_mut(p.id as usize)) {
                    *d = i32::from(p.value);
                }
                // The beacon's powers, one more than their numbers.
                if let Some(m) = self.other.as_mut().filter(|m| m.kind == Kind::Beacon && (1..3).contains(&p.id)) {
                    m.state_of.powers[p.id as usize - 1] = (p.value > 0).then(|| i32::from(p.value) - 1);
                }
            }
            play::Clientbound::SetPlayerInventory(p) => {
                // Inventory.java's numbers: hotbar 0..9, the rest 9..36, feet to head 36..40, off hand 40.
                let to = match p.slot {
                    i @ 0..9 => HOTBAR as i32 + i,
                    i @ 9..36 => i,
                    i @ 36..40 => 8 - (i - 36),
                    40 => OFF_HAND as i32,
                    _ => return,
                };
                self.own.slots[to as usize] = slot(&p.item);
                self.share(true);
            }
            play::Clientbound::UpdateRecipes(p) => self.cuts = station::cuts(p),
            play::Clientbound::MerchantOffers(p) => {
                if let Some(m) = self.other.as_mut().filter(|m| m.id == p.container) {
                    (m.state_of.offers, m.state_of.level) = (p.offers, p.level);
                    // Straight to the offers: that is what one is here for.
                    self.cursor = m.places.len();
                }
            }
            play::Clientbound::MountScreenOpen(p) => {
                self.other = Some(Menu::new(p.container, Kind::Mount(p.columns.clamp(0, 5) as usize), "Horse".into()));
                self.share(true);
                (self.cursor, self.showing_own, self.creative) = (0, false, None);
            }
            play::Clientbound::SetCursorItem(p) if self.creative.is_none() => self.carried = slot(&p.item),
            play::Clientbound::OpenScreen(p) => {
                self.other = Some(Menu::new(p.container, Kind::of(p.menu), rich(&p.title, words)));
                self.share(true);
                (self.pointer, self.finger, self.last) = (None, None, None);
                self.cursor = 0;
                self.showing_own = false;
                self.creative = None;
            }
            play::Clientbound::ContainerClose(_) => {
                self.other = None;
                self.showing_own = false;
                self.carried = None;
            }
            _ => {}
        }
    }

    /// The player's slots are the same ones in every screen: what is said of them in one holds in the
    /// other. `own`: it was said of the player's own.
    fn share(&mut self, own: bool) {
        if let Some(m) = &mut self.other {
            let first = m.kind.layout().2.len();
            for i in 0..36 {
                let (a, b) = (&mut self.own.slots[9 + i], &mut m.slots[first + i]);
                if own { b.clone_from(a) } else { a.clone_from(b) }
            }
        }
    }

    /// `held`: which of the hotbar's is in hand.
    pub fn open_own(&mut self, creative: bool, held: usize) {
        (self.pointer, self.finger, self.last) = (None, None, None);
        if creative {
            self.creative = Some(Creative { tab: self.last_tab, row: 0, search: String::new(), at: 0 });
        } else {
            self.showing_own = true;
            self.cursor = HOTBAR + held;
        }
    }

    /// The player lets one thing go, or all of them, out of the hand: gone at once, as the server takes
    /// for granted. False if there was nothing.
    pub fn drop_held(&mut self, held: usize, all: bool) -> bool {
        let s = &mut self.own.slots[HOTBAR + held];
        let Some(h) = s.clone() else { return false };
        *s = (!all && h.count > 1).then(|| Arc::new(Stack { count: h.count - 1, ..(*h).clone() }));
        self.share(true);
        true
    }

    /// Player.getInventory().setItem with the two hands swapped.
    pub fn swap_hands(&mut self, held: usize) {
        self.own.slots.swap(HOTBAR + held, OFF_HAND);
        self.share(true);
    }

    /// Closes what is open; the packet that tells the server so.
    pub fn close(&mut self) -> Option<play::Serverbound> {
        self.carried = None;
        (self.pointer, self.finger, self.last) = (None, None, None);
        if let Some(c) = self.creative.take() {
            self.last_tab = c.tab;
            return None;
        }
        let id = self.other.take().map_or(0, |m| m.id);
        self.showing_own = false;
        self.from_creative = false;
        Some(play::Serverbound::ContainerClose(play::ContainerClose { container: id }))
    }

    fn menu(&self) -> &Menu {
        self.other.as_ref().unwrap_or(&self.own)
    }

    /// Everywhere the cursor can be, from the screen's corner.
    fn spots(&self) -> Vec<[f32; 4]> {
        if self.creative.is_some() {
            return (0..54).map(creative_place).map(|(x, y)| [x - 1.0, y - 1.0, 18.0, 18.0]).collect();
        }
        let slots = self.menu().places.iter().map(|&(x, y)| [x - 1.0, y - 1.0, 18.0, 18.0]);
        slots.chain(self.buttons().iter().map(|b| b.at)).collect()
    }

    fn at(&self) -> usize {
        self.creative.as_ref().map_or(self.cursor, |c| c.at)
    }

    fn go(&mut self, to: usize) {
        match &mut self.creative {
            Some(c) => c.at = to,
            None => self.cursor = to,
        }
    }

    fn corner(&self) -> (f32, f32) {
        if self.creative.is_some() { creative_corner() } else { self.menu().corner() }
    }

    /// Moves a list by rows, where there is one that goes on; false if not.
    pub fn roll(&mut self, by: i32) -> bool {
        if let Some(c) = &mut self.creative {
            let rows = creative_list(&self.tabs[c.tab], &c.search, &self.names).len().div_ceil(9);
            let to = (c.row as i32 + by).clamp(0, rows.saturating_sub(5) as i32) as usize;
            return std::mem::replace(&mut c.row, to) != to;
        }
        let items = self.items.clone();
        self.other.as_mut().is_some_and(|m| station::roll(m, &items, &self.cuts, by))
    }

    /// The pointer follows the left stick, and the cursor the pointer; let go, it rests on its slot.
    pub fn steer(&mut self, x: f32, y: f32, dt: f32) {
        let far = (x * x + y * y).sqrt();
        if far < 0.01 {
            self.pointer = None;
            return;
        }
        let (cx, cy) = self.corner();
        let spots = self.spots();
        let here = spots.get(self.at()).map_or((WIDTH / 2.0, HEIGHT / 2.0), |s| (cx + s[0] + s[2] / 2.0, cy + s[1] + s[3] / 2.0));
        let p = self.pointer.unwrap_or(here);
        // Slow for a slot beside, fast across the screen.
        let speed = 60.0 + 190.0 * far * far;
        let p = ((p.0 + x / far * speed * dt).clamp(0.0, WIDTH - 1.0), (p.1 - y / far * speed * dt).clamp(0.0, HEIGHT - 1.0));
        self.pointer = Some(p);
        let away = |s: &[f32; 4]| {
            let dx = (s[0] - (p.0 - cx)).max(p.0 - cx - s[0] - s[2]).max(0.0);
            let dy = (s[1] - (p.1 - cy)).max(p.1 - cy - s[1] - s[3]).max(0.0);
            dx * dx + dy * dy
        };
        if let Some((i, _)) = spots.iter().enumerate().min_by(|a, b| away(a.1).total_cmp(&away(b.1))) {
            self.go(i);
        }
    }

    /// Moves the cursor one on with the D-pad: to what is straight that way if there is anything, and at
    /// the end of a row round to its other end.
    pub fn step(&mut self, dx: f32, dy: f32) {
        self.pointer = None;
        let spots = self.spots();
        let at = self.at();
        let Some(&here) = spots.get(at) else { return };
        // At the end of a list, the list moves.
        let in_list = |i: usize| if self.creative.is_some() { i < 45 } else { i >= self.menu().places.len() };
        let edge = |s: &[f32; 4]| (s[0] - here[0]).abs() < 1.0 && (s[1] - here[1]) * dy > 1.0;
        if dy != 0.0 && in_list(at) && !spots.iter().enumerate().any(|(i, s)| in_list(i) && edge(s)) && self.roll(dy as i32) {
            return;
        }
        let middle = |s: &[f32; 4]| (s[0] + s[2] / 2.0, s[1] + s[3] / 2.0);
        let (x, y) = middle(&here);
        let across = usize::from(dx != 0.0);
        let apart = |s: &[f32; 4]| (s[across] - here[across] - here[across + 2]).max(here[across] - s[across] - s[across + 2]).max(0.0);
        let along = |s: &[f32; 4]| (middle(s).0 - x) * dx + (middle(s).1 - y) * dy;
        let off = |s: &[f32; 4]| ((middle(s).0 - x) * dy + (middle(s).1 - y) * dx).abs();
        let next = spots.iter().enumerate().filter(|(_, s)| along(s) > 4.0).map(|(i, s)| (along(s) + apart(s) * 6.0 + off(s) * 0.1, i));
        let round = || spots.iter().enumerate().filter(|(i, s)| *i != at && off(s) < 2.0 && apart(s) == 0.0).map(|(i, s)| (along(s), i)).min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, i)) = next.min_by(|a, b| a.0.total_cmp(&b.0)).or_else(|| if dx != 0.0 { round() } else { None }) {
            self.go(i);
        }
    }

    fn buttons(&self) -> Vec<station::Button> {
        station::buttons(self.menu(), &self.items, &self.cuts)
    }

    /// The button the cursor is on, or one that is touched.
    pub fn press(&mut self, touch: Option<(f32, f32)>) -> Option<Pressed> {
        if self.creative.is_some() || self.other.is_none() {
            return None;
        }
        let (cx, cy) = self.menu().corner();
        let slots = self.menu().places.len();
        let list = self.buttons();
        let n = match touch {
            Some((x, y)) => list.iter().position(|b| (b.at[0]..b.at[0] + b.at[2]).contains(&(x - cx)) && (b.at[1]..b.at[1] + b.at[3]).contains(&(y - cy)))?,
            None => self.cursor.checked_sub(slots)?,
        };
        let b = list.get(n)?;
        self.cursor = slots + n;
        if !b.on {
            return Some(Pressed::Nothing);
        }
        let m = self.other.as_mut()?;
        Some(match station::press(m, b.act) {
            // One that has no name of its own starts from its kind's.
            Pressed::Type(name) if name.is_empty() => Pressed::Type(m.slots[0].as_ref().and_then(|s| self.names.get(s.item as usize)).cloned().unwrap_or_default()),
            p => p,
        })
    }

    /// The anvil's item gets a name.
    pub fn rename(&mut self, name: String) -> Option<play::Serverbound> {
        let m = self.other.as_mut().filter(|m| m.kind == Kind::Anvil)?;
        m.state_of.name.clone_from(&name);
        Some(play::Serverbound::RenameItem(play::RenameItem { name }))
    }

    /// What a touch is on: a creative tab turns to it, a slot gets the cursor.
    fn find(&mut self, x: f32, y: f32) -> Option<usize> {
        let (cx, cy) = self.corner();
        let (x, y) = (x - cx, y - cy);
        if let Some(c) = &mut self.creative {
            for (i, t) in self.tabs.iter().enumerate() {
                let (tx, ty) = tab_place(t);
                if (tx..tx + 26.0).contains(&x) && (ty..ty + 32.0).contains(&y) {
                    (c.tab, c.row, c.at) = (i, 0, 0);
                    c.search.clear();
                    self.own_tab();
                    return None;
                }
            }
        }
        let slots = if self.creative.is_some() { 54 } else { self.menu().places.len() };
        self.spots().iter().take(slots).position(|s| (s[0]..s[0] + s[2]).contains(&x) && (s[1]..s[1] + s[3]).contains(&y))
    }

    /// Whether a place on the screen is off the window, where what is held is let go.
    fn outside(&self, x: f32, y: f32) -> bool {
        let (cx, cy) = self.corner();
        let (w, h) = if self.creative.is_some() { (195.0, 136.0) } else { self.menu().size };
        let edge = if self.creative.is_some() { 32.0 } else { 4.0 };
        x < cx - 4.0 || y < cy - edge || x > cx + w + 4.0 || y > cy + h + edge
    }

    /// A finger on the GamePad's screen, every frame. On a slot it takes what is there; let go over
    /// another, it puts it there, and on the same one it keeps it for the next touch. A second touch at
    /// once sends the stack across. Off the window, what is held is dropped.
    pub fn finger(&mut self, now: Option<(f32, f32)>) -> Vec<play::Serverbound> {
        let Some(p) = now else {
            let Some(((x, y), from, took)) = self.finger.take() else { return Vec::new() };
            let to = self.find(x, y);
            if took && to != from {
                if let Some(i) = to {
                    self.go(i);
                    return self.click(Click::Whole);
                }
                if self.outside(x, y) {
                    return self.click_at(OUTSIDE, Input::Pickup { half: false });
                }
            }
            return Vec::new();
        };
        if let Some(f) = &mut self.finger {
            f.0 = p;
            return Vec::new();
        }
        self.pointer = None;
        let held = self.carried.is_some();
        let Some(i) = self.find(p.0, p.1) else {
            self.finger = Some((p, None, false));
            return if held && self.outside(p.0, p.1) { self.click_at(OUTSIDE, Input::Pickup { half: false }) } else { Vec::new() };
        };
        self.go(i);
        let again = self.last.take().is_some_and(|(l, t)| l == i && t.elapsed().as_millis() < DOUBLE_MS);
        if again && held && self.creative.is_none() {
            self.finger = Some((p, Some(i), false));
            let mut sent = self.click_at(i as i32, Input::Pickup { half: false });
            sent.extend(self.click(Click::Quick));
            return sent;
        }
        let sent = self.click(Click::Whole);
        self.finger = Some((p, Some(i), !held && self.carried.is_some()));
        sent
    }

    /// Another creative tab, to the left or right.
    pub fn turn_tab(&mut self, by: isize) {
        if let Some(c) = &mut self.creative {
            c.tab = (c.tab as isize + by).rem_euclid(self.tabs.len() as isize) as usize;
            (c.row, c.at) = (0, 0);
            c.search.clear();
            self.own_tab();
        } else if self.from_creative {
            // From the inventory's tab on to the next.
            let at = self.tabs.iter().position(|t| t.kind == TabKind::Inventory).unwrap_or(0);
            let tab = (at as isize + by).rem_euclid(self.tabs.len() as isize) as usize;
            (self.from_creative, self.showing_own) = (false, false);
            self.creative = Some(Creative { tab, row: 0, search: String::new(), at: 0 });
        }
    }

    /// Creative's inventory tab is the player's own inventory, with its armour.
    fn own_tab(&mut self) {
        if self.creative.as_ref().is_some_and(|c| self.tabs[c.tab].kind == TabKind::Inventory) {
            self.creative = None;
            (self.showing_own, self.from_creative) = (true, true);
            self.cursor = HOTBAR;
        }
    }

    /// Creative's search tab is open: what is typed narrows it.
    pub fn searching(&self) -> Option<&str> {
        let c = self.creative.as_ref()?;
        (self.tabs[c.tab].kind == TabKind::Search).then_some(c.search.as_str())
    }

    pub fn search(&mut self, text: String) {
        if let Some(c) = &mut self.creative {
            (c.search, c.row, c.at) = (text.to_lowercase(), 0, 0);
        }
    }

    /// A click on the slot under the cursor: what to tell the server. In creative the slots are ours to
    /// set.
    pub fn click(&mut self, click: Click) -> Vec<play::Serverbound> {
        if let Some(c) = &self.creative {
            let set = |i: i16, s: &Slot| play::Serverbound::SetCreativeModeSlot(play::SetCreativeModeSlot { slot: i, item: s.as_deref().cloned() });
            let most = |id: i32| self.items.get(id as usize).map_or(64, |u| i32::from(u.stack));
            if click == Click::Drop && self.carried.is_some() {
                return vec![set(-1, &self.carried.take())];
            }
            if c.at < 45 {
                let list = creative_list(&self.tabs[c.tab], &c.search, &self.names);
                let Some(&id) = list.get(c.row * 9 + c.at) else {
                    self.carried = None;
                    return Vec::new();
                };
                let id = i32::from(id);
                let many = if click == Click::Half { 1 } else { most(id) };
                if click == Click::Drop {
                    return vec![set(-1, &Some(Arc::new(Stack::new(id, 1))))];
                }
                if click == Click::Quick {
                    // Straight into the hotbar: an empty place, else nowhere.
                    let Some(to) = (HOTBAR..HOTBAR + 9).find(|i| self.own.slots[*i].is_none()) else { return Vec::new() };
                    self.own.slots[to] = Some(Arc::new(Stack::new(id, many)));
                    return vec![set(to as i16, &self.own.slots[to])];
                }
                self.carried = match &self.carried {
                    Some(s) if s.item == id => Some(Arc::new(Stack::new(id, (s.count + 1).min(most(id))))),
                    Some(_) => None,
                    None => Some(Arc::new(Stack::new(id, many))),
                };
                return Vec::new();
            }
            let i = HOTBAR + c.at - 45;
            match click {
                Click::Quick => self.own.slots[i] = None,
                Click::Drop => {
                    let Some(s) = self.own.slots[i].take() else { return Vec::new() };
                    return vec![set(-1, &Some(s)), set(i as i16, &None)];
                }
                _ => std::mem::swap(&mut self.own.slots[i], &mut self.carried),
            }
            return vec![set(i as i16, &self.own.slots[i])];
        }
        let at = self.cursor;
        if at >= self.menu().places.len() {
            return Vec::new();
        }
        let (last, now) = (self.last.take(), Instant::now());
        let input = match click {
            // Twice in a row gathers everything like it.
            Click::Whole if self.carried.is_some() && last.is_some_and(|(l, t)| l == at && t.elapsed().as_millis() < DOUBLE_MS) => Input::PickupAll,
            Click::Whole => {
                self.last = self.carried.is_none().then_some((at, now));
                Input::Pickup { half: false }
            }
            Click::Half => Input::Pickup { half: true },
            Click::Quick => Input::QuickMove,
            Click::Drop if self.carried.is_some() => return self.click_at(OUTSIDE, Input::Pickup { half: false }),
            Click::Drop => Input::Throw { all: false },
        };
        self.click_at(at as i32, input)
    }

    /// Does a click here, and says so, with what we think came of it.
    fn click_at(&mut self, at: i32, input: Input) -> Vec<play::Serverbound> {
        if self.creative.is_some() {
            return if at == OUTSIDE { self.click(Click::Drop) } else { Vec::new() };
        }
        let items = self.items.clone();
        let own = self.other.is_none();
        let m = self.other.as_mut().unwrap_or(&mut self.own);
        let mut c = Clicks { kind: m.kind, first: m.kind.layout().2.len(), slots: &mut m.slots, carried: &mut self.carried, items: &items, changed: Vec::new() };
        c.click(at, input, false);
        let changed = c.changed;
        let (input, button) = input.wire();
        let p = play::ContainerClick {
            container: m.id,
            state: m.state,
            slot: at as i16,
            button,
            input,
            changed: changed.iter().map(|&i| (i as i16, clicks::hashed(&m.slots[i]))).collect(),
            carried: clicks::hashed(&self.carried),
        };
        self.share(own);
        vec![play::Serverbound::ContainerClick(p)]
    }

    /// A finger is down on the screen.
    pub fn touched(&self) -> bool {
        self.finger.is_some()
    }

    /// The cursor is on a button, not a slot.
    fn on_button(&self) -> bool {
        self.creative.is_none() && self.cursor >= self.menu().places.len()
    }

    /// What the buttons do now.
    fn hints(&self) -> Vec<(&'static str, &'static str)> {
        let held = self.carried.is_some();
        let mut out = Vec::new();
        if self.on_button() {
            out.push(("A", "Select"));
        } else if held {
            out.extend([("A", "Place"), ("Y", "Place One"), ("ZL", "Drop")]);
        } else {
            let there = match &self.creative {
                Some(c) if c.at < 45 => c.row * 9 + c.at < creative_list(&self.tabs[c.tab], &c.search, &self.names).len(),
                Some(c) => self.own.slots[HOTBAR + c.at - 45].is_some(),
                None => self.menu().slots.get(self.cursor).is_some_and(|s| s.is_some()),
            };
            if there {
                let half = if self.creative.is_some() { "Take One" } else { "Take Half" };
                out.extend([("A", "Take"), ("Y", half), ("X", if self.creative.is_some() { "To Hotbar" } else { "Quick Move" }), ("ZL", "Drop")]);
            }
        }
        if self.creative.is_some() || self.from_creative {
            out.push(("L R", "Tabs"));
        }
        if self.searching().is_some() {
            out.push(("-", "Search"));
        }
        out.push(("B", "Close"));
        out
    }

    /// Where the player's own picture goes in the inventory screen (middle of the feet, and how tall).
    pub fn doll(&self, zoom: f32) -> Option<(f32, f32, f32)> {
        if self.creative.is_none() && self.other.is_none() {
            let (x, y) = self.own.corner();
            let out = |v: f32, all: f32| all / 2.0 + (v - all / 2.0) * zoom;
            return Some((out(x + 51.0, WIDTH), out(y + 75.0, HEIGHT), 60.0 * zoom));
        }
        None
    }

    /// How much bigger a screen is drawn where it has the GamePad to itself: three dots for each of its
    /// pixels, if it fits.
    pub fn zoom(&self) -> f32 {
        let (w, h) = self.menu().size;
        if self.creative.is_none() && w <= 280.0 && h <= 167.0 { 1.5 } else { 1.0 }
    }

    /// The screen that is open, or the player's own slots. `focus`: the buttons are for it.
    pub fn draw(&self, c: &mut Canvas, names: &Names, focus: bool, hints: bool, zoom: f32) {
        c.scaled((WIDTH - WIDTH * zoom) / 2.0, (HEIGHT - HEIGHT * zoom) / 2.0, zoom, 0.0, |c| {
            if let Some(m) = &self.creative {
                self.draw_creative(m, c, names, focus);
            } else {
                self.draw_menu(c, names, focus);
            }
            if let Some((x, y)) = self.pointer.filter(|_| focus) {
                c.pointer(x, y);
            }
        });
        if focus && hints {
            c.hints(&self.hints());
        }
    }

    fn draw_menu(&self, c: &mut Canvas, names: &Names, focus: bool) {
        let m = self.menu();
        let (x, y) = m.corner();
        match m.kind {
            Kind::Rows(n) => {
                let top = n as f32 * 18.0 + 17.0;
                c.part(m.picture, 0.0, 0.0, 176.0, top, x, y);
                c.part(m.picture, 0.0, 126.0, 176.0, 96.0, x, y + top);
            }
            _ => c.sprite(m.picture, x, y),
        }
        self.draw_extras(m, c, x, y);
        let here = self.cursor.checked_sub(m.places.len()).filter(|_| focus);
        station::draw(m, c, names, &self.cuts, names.effects, x, y, here);
        if let Kind::Mount(n) = m.kind {
            if n > 0 {
                c.part("container/horse/chest_slots", 0.0, 0.0, n as f32 * 18.0, 54.0, x + 79.0, y + 17.0);
            }
            for (i, name) in ["container/slot/saddle", "container/slot/horse_armor"].iter().enumerate() {
                c.sprite("container/slot", x + 7.0, y + 17.0 + i as f32 * 18.0);
                if m.slots[i].is_none() {
                    c.sprite(name, x + 8.0, y + 18.0 + i as f32 * 18.0);
                }
            }
        }
        for (i, (s, &(sx, sy))) in m.slots.iter().zip(&m.places).enumerate() {
            let here = i == self.cursor && focus;
            if here {
                c.sprite("container/slot_highlight_back", x + sx - 4.0, y + sy - 4.0);
            }
            match s {
                Some(s) => c.item(seen(s), x + sx, y + sy),
                None if m.kind == Kind::Own => {
                    let empty = match i {
                        5 => "container/slot/helmet",
                        6 => "container/slot/chestplate",
                        7 => "container/slot/leggings",
                        8 => "container/slot/boots",
                        45 => "container/slot/shield",
                        _ => "",
                    };
                    c.sprite(empty, x + sx, y + sy);
                }
                None => {
                    // What belongs in an empty place.
                    let empty = match (m.kind, i) {
                        (Kind::Enchanting, 1) => "lapis_lazuli",
                        (Kind::Brewing, 0..=2) => "potion",
                        (Kind::Brewing, 4) => "brewing_fuel",
                        (Kind::Loom, 0) => "banner",
                        (Kind::Loom, 1) => "dye",
                        (Kind::Loom, 2) => "banner_pattern",
                        (Kind::Smithing, 0) => "smithing_template_netherite_upgrade",
                        (Kind::Smithing, 1) => "chestplate",
                        (Kind::Smithing, 2) => "ingot",
                        _ => "",
                    };
                    if !empty.is_empty() {
                        c.sprite(&format!("container/slot/{empty}"), x + sx, y + sy);
                    }
                }
            }
            if here {
                c.sprite("container/slot_highlight_front", x + sx - 4.0, y + sy - 4.0);
            }
        }
        // Titles.
        let across = |c: &Canvas, t: &str| ((m.size.0 - c.width(t)) / 2.0).floor();
        let (tx, ty) = match m.kind {
            Kind::Own => (97.0, 8.0),
            Kind::Grid | Kind::Furnace(_) | Kind::Brewing => (across(c, &m.title), 6.0),
            Kind::Crafting => (29.0, 6.0),
            Kind::Anvil => (60.0, 6.0),
            Kind::Smithing => (44.0, 15.0),
            Kind::Merchant => (136.0, 6.0),
            _ => (8.0, 6.0),
        };
        if m.kind == Kind::Own {
            c.plain("Crafting", x + tx, y + ty, INK);
        } else if m.kind != Kind::Beacon {
            c.plain(&m.title, x + tx, y + ty, INK);
            let mine = m.places[m.places.len() - 36 - usize::from(m.kind == Kind::Crafter)];
            c.plain("Inventory", x + mine.0, y + mine.1 - 12.0, INK);
        }
        // Held, though nobody points: it waits where it was touched.
        if !focus && self.finger.is_none() && self.carried.is_none() {
            return;
        }
        let Some(&(sx, sy)) = m.places.get(self.cursor) else {
            // On a button: what it gives.
            let b = self.buttons();
            if let Some(b) = self.cursor.checked_sub(m.places.len()).and_then(|i| b.get(i)) {
                if let Some(s) = &self.carried {
                    c.item(seen(s), x + b.at[0] + b.at[2] / 2.0, y + b.at[1] + b.at[3] / 2.0);
                }
                if let (station::Act::Trade(n), None) = (b.act, &self.carried)
                    && let Some(o) = m.state_of.offers.get(n)
                {
                    c.tooltip(&names.lines(&o.result), x + b.at[0] + 84.0, y + b.at[1] + 8.0);
                }
                if let station::Act::Power(e, _) = b.act {
                    let name = names.effects.get(e as usize).and_then(|n| names.words.get(&format!("effect.minecraft.{n}"))).cloned().unwrap_or_default();
                    c.tooltip(&[name], x + b.at[0] + 8.0, y + b.at[1] + 8.0);
                }
            }
            return;
        };
        self.pointer(c, names, m.slots.get(self.cursor).and_then(|s| s.as_deref()), x + sx, y + sy);
    }

    /// What is carried, at the cursor; or else the box about the item there.
    fn pointer(&self, c: &mut Canvas, names: &Names, under: Option<&Stack>, x: f32, y: f32) {
        if let Some(s) = &self.carried {
            // In a hand that moves, it moves along.
            let (x, y) = match (self.finger, self.pointer) {
                (Some((p, ..)), _) => (p.0 - 8.0, p.1 - 14.0),
                (_, Some(p)) => (p.0 + 1.0, p.1 + 1.0),
                _ => (x + 4.0, y + 4.0),
            };
            c.item(seen(s), x, y);
        } else if let Some(s) = under {
            let (x, y) = self.pointer.unwrap_or((x + 8.0, y + 8.0));
            c.tooltip(&names.lines(s), x, y);
        }
    }

    /// Flames, arrows and offers.
    fn draw_extras(&self, m: &Menu, c: &mut Canvas, x: f32, y: f32) {
        let d = &m.data;
        match m.kind {
            Kind::Furnace(name) => {
                // Lit time, what it was, cooked so far, how long it takes.
                if d[0] > 0 {
                    let h = (d[0] as f32 * 13.0 / d[1].max(1) as f32).ceil().clamp(0.0, 13.0) + 1.0;
                    c.part(&format!("container/{name}/lit_progress"), 0.0, 14.0 - h, 14.0, h, x + 56.0, y + 36.0 + 14.0 - h);
                }
                let w = (d[2] as f32 * 24.0 / d[3].max(1) as f32).ceil().clamp(0.0, 24.0);
                c.part(&format!("container/{name}/burn_progress"), 0.0, 0.0, w, 16.0, x + 79.0, y + 34.0);
            }
            Kind::Brewing => {
                let fuel = ((18 * d[1] + 19) / 20).clamp(0, 18) as f32;
                c.part("container/brewing_stand/fuel_length", 0.0, 0.0, fuel, 4.0, x + 60.0, y + 44.0);
                if d[0] > 0 {
                    let h = (28.0 * (1.0 - d[0] as f32 / 400.0)).floor();
                    c.part("container/brewing_stand/brew_progress", 0.0, 0.0, 9.0, h, x + 97.0, y + 16.0);
                    let b = [29.0, 24.0, 20.0, 16.0, 11.0, 6.0, 0.0][(d[0] / 2 % 7) as usize];
                    c.part("container/brewing_stand/bubbles", 0.0, 29.0 - b, 12.0, b, x + 63.0, y + 14.0 + 29.0 - b);
                }
            }
            Kind::Anvil => {
                if (m.slots[0].is_some() || m.slots[1].is_some()) && m.slots[2].is_none() {
                    c.sprite("container/anvil/error", x + 99.0, y + 45.0);
                }
                if d[0] > 0 && m.slots[2].is_some() {
                    let t = format!("Enchantment Cost: {}", d[0]);
                    let w = c.width(&t);
                    c.rect(x + 168.0 - w - 2.0, y + 67.0, w + 4.0, 12.0, [0, 0, 0, 79]);
                    c.text(&t, x + 168.0 - w, y + 69.0, [128, 255, 32, 255]);
                }
            }
            _ => {}
        }
    }

    fn draw_creative(&self, m: &Creative, c: &mut Canvas, names: &Names, focus: bool) {
        let (x, y) = creative_corner();
        let tab = &self.tabs[m.tab];
        let tabs = |c: &mut Canvas, chosen: bool| {
            for (i, t) in self.tabs.iter().enumerate().filter(|(i, _)| (*i == m.tab) == chosen) {
                let _ = i;
                let (tx, ty) = tab_place(t);
                let name = format!("container/creative_inventory/tab_{}_{}_{}", if t.bottom { "bottom" } else { "top" }, if chosen { "selected" } else { "unselected" }, t.column + 1);
                c.sprite(&name, x + tx, y + ty);
                c.item(ui::Stack { item: i32::from(t.icon), count: 1, worn: 0, glint: false }, x + tx + 5.0, y + ty + if t.bottom { 7.0 } else { 9.0 });
            }
        };
        tabs(c, false);
        let picture = match tab.kind {
            TabKind::Search => "container/creative_inventory/tab_item_search",
            _ => "container/creative_inventory/tab_items",
        };
        c.sprite(picture, x, y);
        tabs(c, true);
        if tab.kind == TabKind::Search {
            let blink = if (c.now * 2.0) as i32 % 2 == 0 { "_" } else { "" };
            c.text(&format!("{}{blink}", m.search), x + 82.0, y + 6.0, WHITE);
        }
        c.plain(&tab.title, x + 8.0, y + 6.0, INK);
        let list = creative_list(tab, &m.search, names.items);
        let rows = list.len().div_ceil(9).saturating_sub(5);
        let down = if rows > 0 { m.row as f32 / rows as f32 * 95.0 } else { 0.0 };
        c.sprite(if rows > 0 { "container/creative_inventory/scroller" } else { "container/creative_inventory/scroller_disabled" }, x + 175.0, y + 18.0 + down);
        let mut under = None;
        let mut at = (0.0, 0.0);
        for i in 0..54 {
            let (sx, sy) = creative_place(i);
            let here = i == m.at && focus;
            if here {
                c.sprite("container/slot_highlight_back", x + sx - 4.0, y + sy - 4.0);
            }
            let made;
            let s = if i < 45 {
                made = list.get(m.row * 9 + i).map(|id| Stack::new(i32::from(*id), 1));
                made.as_ref()
            } else {
                self.own.slots[HOTBAR + i - 45].as_deref()
            };
            if let Some(s) = s {
                c.item(seen(s), x + sx, y + sy);
            }
            if here {
                c.sprite("container/slot_highlight_front", x + sx - 4.0, y + sy - 4.0);
                under = s.cloned();
                at = (x + sx, y + sy);
            }
        }
        self.pointer(c, names, under.as_ref(), at.0, at.1);
    }
}

/// Where the creative screen's slots are: the items, then the hotbar.
fn creative_place(i: usize) -> (f32, f32) {
    if i < 45 { (9.0 + (i % 9) as f32 * 18.0, 18.0 + (i / 9) as f32 * 18.0) } else { (9.0 + (i - 45) as f32 * 18.0, 112.0) }
}

fn creative_corner() -> (f32, f32) {
    (((WIDTH - 195.0) / 2.0).floor(), ((HEIGHT - 136.0) / 2.0).floor())
}

/// CreativeModeInventoryScreen.getTabX and getTabY; the last column sits at the right.
fn tab_place(t: &Tab) -> (f32, f32) {
    let x = if t.column >= 5 { 195.0 - 27.0 * f32::from(7 - t.column) + 1.0 } else { f32::from(t.column) * 27.0 };
    (x, if t.bottom { 132.0 } else { -28.0 })
}

fn creative_list(tab: &Tab, search: &str, names: &[String]) -> Vec<u16> {
    if search.is_empty() {
        return tab.items.clone();
    }
    tab.items.iter().copied().filter(|i| names.get(*i as usize).is_some_and(|n| n.to_lowercase().contains(search))).collect()
}

/// What an item is called, with its own name's styles.
fn name_of(s: &Stack, items: &[Item], words: &Words) -> String {
    match s.component(component::CUSTOM_NAME) {
        Some(Component::Text(t)) => rich(t, words),
        _ => items.get(s.item as usize).and_then(|i| ["item", "block"].iter().find_map(|k| words.get(&format!("{k}.minecraft.{}", i.key)))).cloned().unwrap_or_default(),
    }
}
