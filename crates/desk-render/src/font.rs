//! Bitmap fonts and text drawing.
//!
//! Text is placed by the top of its capital letters: `y` is where an "H" starts. Umlaut dots
//! and the like reach above that line, descenders below it.

use crate::frame::Canvas;

pub struct Glyph {
    pub ch: char,
    pub width: u8,
    /// One bit mask per row, from `above` rows over the capital line down to the descender;
    /// the leftmost pixel is the highest of the `width` bits.
    pub rows: &'static [u16],
}

pub struct Font {
    /// Rows above the capital line (room for umlaut dots).
    pub above: u8,
    /// Height of a capital letter.
    pub cap: u8,
    /// Rows below the baseline (descenders).
    pub below: u8,
    /// Empty columns added after every glyph (0 when the glyphs already include it).
    pub spacing: u8,
    /// Write ß as "SS" (the small font has no readable ß).
    pub sharp_s_as_ss: bool,
    /// Sorted by character.
    pub glyphs: &'static [Glyph],
}

/// A font at a whole-pixel scale.
#[derive(Clone, Copy)]
pub struct Style {
    pub font: &'static Font,
    pub scale: i32,
    /// Every digit takes the width of the widest one, so numbers that change (word counts,
    /// countdowns) don't make the text after them shift.
    pub tabular: bool,
}

impl Font {
    pub const fn at(&'static self, scale: i32) -> Style {
        Style { font: self, scale, tabular: false }
    }

    fn find(&self, ch: char) -> Option<&Glyph> {
        self.glyphs.binary_search_by(|g| g.ch.cmp(&ch)).ok().map(|i| &self.glyphs[i])
    }

    /// The glyph for a character: itself, else its capital, else the plain letter for accented
    /// ones (é -> e, from calendar titles and such), else "?".
    pub fn glyph(&self, ch: char) -> &Glyph {
        self.find(ch)
            .or_else(|| ch.to_uppercase().next().and_then(|u| self.find(u)))
            .or_else(|| plain(ch).and_then(|p| self.find(p).or_else(|| self.find(p.to_ascii_uppercase()))))
            .or_else(|| self.find('?'))
            .expect("every font has a question mark")
    }
}

impl Style {
    /// The same style with fixed-width digits.
    pub const fn tabular(self) -> Style {
        Style { tabular: true, ..self }
    }

    /// Width of the widest digit (the cell every digit gets when tabular).
    fn digit_cell(&self) -> i32 {
        ('0'..='9').map(|c| self.font.glyph(c).width as i32).max().unwrap_or(0)
    }

    /// The advance of one glyph, and how far to shift it inside that space.
    fn advance(&self, ch: char, glyph_w: i32) -> (i32, i32) {
        if self.tabular && ch.is_ascii_digit() {
            let cell = self.digit_cell();
            (cell, (cell - glyph_w) / 2)
        } else {
            (glyph_w, 0)
        }
    }

    /// The text as this font writes it.
    fn spelled<'a>(&self, text: &'a str) -> alloc::borrow::Cow<'a, str> {
        if self.font.sharp_s_as_ss && text.contains('ß') {
            alloc::borrow::Cow::Owned(text.replace('ß', "SS"))
        } else {
            alloc::borrow::Cow::Borrowed(text)
        }
    }

    /// Height of a capital letter in pixels.
    pub fn cap(&self) -> i32 {
        self.font.cap as i32 * self.scale
    }

    /// Pixels reaching above the capital line (umlaut dots).
    pub fn above(&self) -> i32 {
        self.font.above as i32 * self.scale
    }

    pub fn width(&self, text: &str) -> i32 {
        let text = &*self.spelled(text);
        let n = text.chars().count() as i32;
        let w: i32 = text.chars().map(|c| self.advance(c, self.font.glyph(c).width as i32).0).sum();
        let spacing = self.font.spacing as i32;
        ((w + spacing * n) * self.scale - spacing * self.scale).max(0)
    }

    /// Draws text with the top of its capitals at `y`; returns the x after the last glyph.
    pub fn draw(&self, f: &mut impl Canvas, text: &str, mut x: i32, y: i32, ink: bool) -> i32 {
        let text = &*self.spelled(text);
        let s = self.scale;
        let top = y - self.above();
        for ch in text.chars() {
            let g = self.font.glyph(ch);
            let w = g.width as i32;
            let (advance, shift) = self.advance(ch, w);
            for (j, &row) in g.rows.iter().enumerate() {
                for i in 0..w {
                    if row >> (w - 1 - i) & 1 == 1 {
                        f.rect(x + (shift + i) * s, top + j as i32 * s, s, s, ink);
                    }
                }
            }
            x += (advance + self.font.spacing as i32) * s;
        }
        x
    }

    pub fn draw_centered(&self, f: &mut impl Canvas, text: &str, cx: i32, y: i32, ink: bool) {
        self.draw(f, text, cx - self.width(text) / 2, y, ink);
    }

    pub fn draw_right(&self, f: &mut impl Canvas, text: &str, right: i32, y: i32, ink: bool) {
        self.draw(f, text, right - self.width(text), y, ink);
    }

    /// Shortens text with ".." so it fits in `max` pixels.
    pub fn fit(&self, text: &str, max: i32) -> alloc::string::String {
        use alloc::string::String;
        if self.width(text) <= max {
            return String::from(text);
        }
        let mut s = String::from(text);
        while !s.is_empty() {
            s.pop();
            let t = alloc::format!("{}..", s.trim_end());
            if self.width(&t) <= max {
                return t;
            }
        }
        String::from("..")
    }
}

/// The plain letter or sign for characters the fonts don't have.
fn plain(ch: char) -> Option<char> {
    Some(match ch {
        'à' | 'á' | 'â' | 'ã' | 'å' | 'ā' => 'a',
        'À' | 'Á' | 'Â' | 'Ã' | 'Å' | 'Ā' => 'A',
        'è' | 'é' | 'ê' | 'ë' | 'ē' => 'e',
        'È' | 'É' | 'Ê' | 'Ë' | 'Ē' => 'E',
        'ì' | 'í' | 'î' | 'ï' => 'i',
        'Ì' | 'Í' | 'Î' | 'Ï' => 'I',
        'ò' | 'ó' | 'ô' | 'õ' | 'ø' => 'o',
        'Ò' | 'Ó' | 'Ô' | 'Õ' | 'Ø' => 'O',
        'ù' | 'ú' | 'û' => 'u',
        'Ù' | 'Ú' | 'Û' => 'U',
        'ç' | 'ć' | 'č' => 'c',
        'Ç' | 'Ć' | 'Č' => 'C',
        'ñ' | 'ń' => 'n',
        'Ñ' | 'Ń' => 'N',
        'ý' | 'ÿ' => 'y',
        'Ý' => 'Y',
        'š' | 'ś' => 's',
        'Š' | 'Ś' => 'S',
        'ž' | 'ź' | 'ż' => 'z',
        'Ž' | 'Ź' | 'Ż' => 'Z',
        'ł' => 'l',
        'Ł' => 'L',
        '‘' | '’' | '´' | '`' => '\'',
        '“' | '”' | '„' => '"',
        '–' | '—' => '-',
        '·' | '•' => '.',
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use crate::fonts::JERSEY10;

    #[test]
    fn accented_letters_fall_back_to_plain_ones() {
        assert_eq!(JERSEY10.glyph('é').ch, 'e');
        assert_eq!(JERSEY10.glyph('Ç').ch, 'C');
        assert_eq!(JERSEY10.glyph('–').ch, '-');
        assert_eq!(JERSEY10.glyph('ä').ch, 'ä');
        assert_eq!(JERSEY10.glyph('🎉').ch, '?');
    }

    #[test]
    fn tabular_digits_keep_the_slash_still() {
        let n = JERSEY10.at(1).tabular();
        // The slash sits at the same place whatever the first number is.
        assert_eq!(n.width("1.111 / "), n.width("8.888 / "));
        assert_ne!(JERSEY10.at(1).width("1.111 / "), JERSEY10.at(1).width("8.888 / "));
    }

    #[test]
    fn small_font_writes_sharp_s_as_ss() {
        use crate::fonts::SMALL;
        let s = SMALL.at(1);
        assert_eq!(s.width("GRÜßE"), s.width("GRÜSSE"));
        assert_eq!(JERSEY10.glyph('ß').ch, 'ß');
        // Umlaut dots sit above the capital line; the letter keeps its full height.
        assert_eq!(SMALL.above, 2);
        assert_eq!(SMALL.glyph('Ä').rows.len(), 7);
    }
}
