//! Big title lettering (Cinzel, from [`crate::cinzel`]): glyphs wider than the small fonts'
//! 16 pixels, placed at the letter's own advance. Text is placed by the top of its capitals, as
//! with [`crate::font`].

use crate::frame::Canvas;
use alloc::string::String;
use alloc::vec::Vec;

pub struct TitleGlyph {
    pub ch: char,
    /// Columns in `rows` (the advance plus any ink reaching past it).
    pub width: u8,
    /// How far the next letter starts.
    pub advance: u8,
    /// Columns of ink left of where the letter starts.
    pub left: u8,
    /// One mask per row from the top of the line; the leftmost pixel is the highest of `width` bits.
    pub rows: &'static [u64],
}

pub struct TitleFont {
    /// Rows above the capital line.
    pub above: u8,
    pub cap: u8,
    pub below: u8,
    /// Sorted by character.
    pub glyphs: &'static [TitleGlyph],
}

impl TitleFont {
    /// The glyph for a character: itself, else its capital, else a space.
    pub fn glyph(&self, ch: char) -> &TitleGlyph {
        let find = |c: char| self.glyphs.binary_search_by(|g| g.ch.cmp(&c)).ok().map(|i| &self.glyphs[i]);
        find(ch).or_else(|| ch.to_uppercase().next().and_then(find)).or_else(|| find(' ')).expect("every title font has a space")
    }

    pub fn cap(&self) -> i32 {
        self.cap as i32
    }

    pub fn width(&self, text: &str) -> i32 {
        text.chars().map(|c| self.glyph(c).advance as i32).sum()
    }

    /// Draws the first `letters` letters of `text` with the top of its capitals at `y`.
    pub fn draw_part(&self, f: &mut impl Canvas, text: &str, letters: usize, mut x: i32, y: i32, ink: bool) {
        let top = y - self.above as i32;
        for ch in text.chars().take(letters) {
            let g = self.glyph(ch);
            let w = g.width as i32;
            let left = x - g.left as i32;
            for (j, &row) in g.rows.iter().enumerate() {
                for i in 0..w {
                    if row >> (w - 1 - i) & 1 == 1 {
                        f.set(left + i, top + j as i32, ink);
                    }
                }
            }
            x += g.advance as i32;
        }
    }

    pub fn draw_centered(&self, f: &mut impl Canvas, text: &str, cx: i32, y: i32, ink: bool) {
        self.draw_part(f, text, usize::MAX, cx - self.width(text) / 2, y, ink);
    }

    /// The text broken at spaces into as few lines as fit in `max` pixels (a word wider than
    /// that gets a line of its own).
    pub fn lines(&self, text: &str, max: i32) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for word in text.split_whitespace() {
            match out.last_mut() {
                Some(line) if self.width(&alloc::format!("{line} {word}")) <= max => {
                    line.push(' ');
                    line.push_str(word);
                }
                _ => out.push(String::from(word)),
            }
        }
        out
    }
}
