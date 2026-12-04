//! A keyboard on the screen, for chat, the server's address and the player's name: by touch, or
//! with the D-pad and A.

use crate::controls::Controls;
use crate::ui::{Canvas, HEIGHT, WHITE, WIDTH};

const PLAIN: [&str; 4] = ["1234567890-_", "qwertyuiop/:", "asdfghjkl'\"@", "zxcvbnm,.?!&"];
const SHIFTED: [&str; 4] = ["!@#$%^&*()+=", "QWERTYUIOP\\;", "ASDFGHJKL[]~", "ZXCVBNM<>{}|"];
const WORDS: [&str; 4] = ["Shift", "Space", "Delete", "Done"];
const COLUMNS: usize = 12;
const KEY: (f32, f32) = (26.0, 18.0);
/// The keys' top left corner.
const LEFT: f32 = (WIDTH - COLUMNS as f32 * KEY.0) / 2.0;
const TOP: f32 = HEIGHT - 5.0 * KEY.1 - 16.0;

pub struct Keyboard {
    prompt: String,
    pub text: String,
    /// The most letters it takes.
    most: usize,
    shift: bool,
    at: (usize, usize),
    /// Minus starts a new line.
    pub lines: bool,
}

pub enum Typed {
    /// Still typing.
    More,
    Done(String),
    Cancelled,
}

impl Keyboard {
    pub fn new(prompt: &str, text: &str, most: usize) -> Keyboard {
        Keyboard { prompt: prompt.into(), text: text.into(), most, shift: false, at: (1, 0), lines: false }
    }

    pub fn input(&mut self, c: &Controls) -> Typed {
        let (row, column) = &mut self.at;
        // The bottom row's four words are three columns wide each.
        let step = if *row == 4 { 3 } else { 1 };
        if c.left {
            *column = (*column / step * step + COLUMNS - step) % COLUMNS;
        }
        if c.right {
            *column = (*column / step * step + step) % COLUMNS;
        }
        if c.up {
            *row = (*row + 4) % 5;
        }
        if c.down {
            *row = (*row + 1) % 5;
        }
        if let Some((x, y)) = c.touch {
            let (column, row) = (((x - LEFT) / KEY.0).floor(), ((y - TOP) / KEY.1).floor());
            if (0.0..COLUMNS as f32).contains(&column) && (0.0..5.0).contains(&row) {
                self.at = (row as usize, column as usize);
                return self.press();
            }
        }
        if c.a {
            return self.press();
        }
        if c.y {
            self.letter(' ');
        }
        if c.x {
            self.shift = !self.shift;
        }
        if c.minus && self.lines {
            self.letter('\n');
        }
        if c.plus {
            return Typed::Done(std::mem::take(&mut self.text));
        }
        // B takes letters back; with none left, it goes back.
        if c.b && self.text.pop().is_none() {
            return Typed::Cancelled;
        }
        Typed::More
    }

    fn letter(&mut self, c: char) {
        if self.text.chars().count() < self.most {
            self.text.push(c);
        }
    }

    fn press(&mut self) -> Typed {
        let (row, column) = self.at;
        match (row, column / 3) {
            (4, 0) => self.shift = !self.shift,
            (4, 1) => self.letter(' '),
            (4, 2) => {
                self.text.pop();
            }
            (4, _) => return Typed::Done(std::mem::take(&mut self.text)),
            _ => {
                let rows = if self.shift { SHIFTED } else { PLAIN };
                self.letter(char::from(rows[row].as_bytes()[column]));
                self.shift = false;
            }
        }
        Typed::More
    }

    pub fn draw(&self, c: &mut Canvas) {
        c.rect(0.0, TOP - 34.0, WIDTH, HEIGHT - TOP + 34.0, [0, 0, 0, 200]);
        c.text(&self.prompt, LEFT, TOP - 30.0, [170, 170, 170, 255]);
        c.rect(LEFT, TOP - 19.0, COLUMNS as f32 * KEY.0, 14.0, [40, 40, 40, 255]);
        // The end of a long text, so the place being typed at shows.
        let mut shown = format!("{}_", self.text.rsplit('\n').next().unwrap_or(""));
        while c.width(&shown) > COLUMNS as f32 * KEY.0 - 8.0 {
            shown.remove(0);
        }
        c.text(&shown, LEFT + 4.0, TOP - 16.0, WHITE);
        let mut key = |x: f32, y: f32, w: f32, label: &str, here: bool| {
            c.rect(x + 1.0, y + 1.0, w - 2.0, KEY.1 - 2.0, if here { [230, 230, 230, 255] } else { [70, 70, 70, 255] });
            let color = if here { [20, 20, 20, 255] } else { WHITE };
            c.plain(label, x + ((w - c.width(label)) / 2.0).round(), y + 5.0, color);
        };
        let rows = if self.shift { SHIFTED } else { PLAIN };
        for (r, row) in rows.iter().enumerate() {
            for (i, _) in row.bytes().enumerate() {
                key(LEFT + i as f32 * KEY.0, TOP + r as f32 * KEY.1, KEY.0, &row[i..=i], self.at == (r, i));
            }
        }
        for (i, word) in WORDS.iter().enumerate() {
            key(LEFT + i as f32 * 3.0 * KEY.0, TOP + 4.0 * KEY.1, KEY.0 * 3.0, word, self.at.0 == 4 && self.at.1 / 3 == i);
        }
        c.centred(if self.lines { "A press   B delete   Y space   X shift   - new line   + done" } else { "A press   B delete   Y space   X shift   + done" }, HEIGHT - 12.0, [150, 150, 150, 255]);
    }
}
