//! Pixel icons. Each is a list of rows: `#` ink, `o` paper (covers what is underneath),
//! `:` dithered grey, `.` see-through. Drawn at whole-pixel scales.

use crate::frame::{Canvas, Frame};

pub type Icon = &'static [&'static str];

pub fn draw(f: &mut impl Canvas, icon: Icon, x: i32, y: i32, scale: i32) {
    for (j, row) in icon.iter().enumerate() {
        for (i, c) in row.chars().enumerate() {
            let (px, py) = (x + i as i32 * scale, y + j as i32 * scale);
            match c {
                '#' => f.rect(px, py, scale, scale, true),
                'o' => f.rect(px, py, scale, scale, false),
                ':' => f.rect(px, py, scale, scale, (i + j) % 2 == 0),
                _ => {}
            }
        }
    }
}

pub const THERMOMETER: Icon = &[".###.", ".#.#.", ".#.#.", ".###.", ".###.", "#####", "#####", "#####", ".###."];
pub const DROP: Icon = &["...#...", "...#...", "..###..", "..###..", ".#####.", "#######", "#######", "#######", ".#####."];
pub const FEATHER: Icon = &[".......##", "......#o#", ".....#oo#", "....#oo#.", "...#oo#..", "..#oo#...", "..###....", ".#.......", "#........"];

/// Battery outline with up to four bars, 22 x 10 pixels.
pub fn battery(f: &mut Frame, x: i32, y: i32, percent: u8, charging: Option<u32>) {
    f.frame(x, y, 20, 10);
    f.rect(x + 20, y + 3, 2, 4, true);
    let level = ((percent.min(100) as i32) * 4 + 50) / 100;
    // Charging: from the level up, one more bar each step, then again (full stays full).
    let bars = match charging {
        Some(step) if level < 4 => level + (step % (5 - level as u32)) as i32,
        _ => level,
    };
    for i in 0..bars {
        f.rect(x + 2 + i * 4, y + 2, 3, 6, true);
    }
}

/// The Wi-Fi sign, 15 x 11 pixels.
const WIFI: Icon = &[
    "....#######....",
    "..##.......##..",
    ".#...........#.",
    "#....#####....#",
    "...##.....##...",
    "..#.........#..",
    "......###......",
    ".....#...#.....",
    "...............",
    "......###......",
    "......###......",
];

/// "No Wi-Fi": the Wi-Fi sign with a stroke through it (top right to bottom left, with a paper
/// edge so it stays readable), 16 x 11 pixels.
pub fn no_wifi(f: &mut impl Canvas, x: i32, y: i32) {
    draw(f, WIFI, x, y, 1);
    for j in 0..11 {
        let sx = x + 13 - j * 13 / 10;
        f.rect(sx - 1, y + j, 1, 1, false);
        f.rect(sx + 2, y + j, 1, 1, false);
        f.rect(sx, y + j, 2, 1, true);
    }
}

/// A framed bar, filled solid up to `fraction` and dotted for the rest.
pub fn progress(f: &mut Frame, x: i32, y: i32, w: i32, h: i32, fraction: f32) {
    f.frame(x, y, w, h);
    f.dither(x + 2, y + 2, w - 4, h - 4);
    let fill = ((w - 4) as f32 * fraction.clamp(0.0, 1.0)) as i32;
    f.rect(x + 2, y + 2, fill, h - 4, true);
}

/// The kinds of weather the display shows (the user's icon set).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weather {
    Clear,
    PartlyCloudy,
    Cloudy,
    Fog,
    Rain,
    HeavyRain,
    Sleet,
    Snow,
    ThunderRain,
    SevereStorm,
}

impl Weather {
    /// From a WMO weather code as Open-Meteo reports it.
    pub fn from_wmo(code: u8) -> Self {
        match code {
            0 => Self::Clear,
            1 | 2 => Self::PartlyCloudy,
            3 => Self::Cloudy,
            45 | 48 => Self::Fog,
            51..=55 | 61 | 63 | 80 => Self::Rain,
            65 | 81 | 82 => Self::HeavyRain,
            56 | 57 | 66 | 67 => Self::Sleet,
            71..=77 | 85 | 86 => Self::Snow,
            95 => Self::ThunderRain,
            96 | 99 => Self::SevereStorm,
            _ => Self::Cloudy,
        }
    }

    /// The icon, 19 x 14 cells (drawn at 2x on the clock). Some kinds have a night version.
    pub fn icon(self, night: bool) -> Icon {
        use weather::*;
        match (self, night) {
            (Self::Clear, false) => SUN,
            (Self::Clear, true) => CLEAR_NIGHT,
            (Self::PartlyCloudy, false) => PARTLY,
            (Self::PartlyCloudy, true) => PARTLY_NIGHT,
            (Self::Cloudy, _) => CLOUDY,
            (Self::Fog, _) => FOG,
            (Self::Rain, _) => RAIN,
            (Self::HeavyRain, _) => HEAVY_RAIN,
            (Self::Sleet, _) => SLEET,
            (Self::Snow, false) => SNOW,
            (Self::Snow, true) => SNOW_NIGHT,
            (Self::ThunderRain, _) => THUNDER_RAIN,
            (Self::SevereStorm, _) => SEVERE,
        }
    }
}

/// The weather icons the user supplied, redrawn in the display's two colours.
#[path = "weather_icons.rs"]
mod weather;

#[cfg(test)]
mod battery_tests {
    use super::*;
    use alloc::vec::Vec;
    use crate::frame::Canvas;

    fn bars(percent: u8, charging: Option<u32>) -> usize {
        let mut f = Frame::new();
        battery(&mut f, 0, 0, percent, charging);
        // The middle of each bar's column.
        (0..4).filter(|i| f.get(3 + i * 4, 5)).count()
    }

    #[test]
    fn charging_fills_up_from_the_level() {
        assert_eq!(bars(25, None), 1);
        let steps: Vec<usize> = (0..5).map(|s| bars(25, Some(s))).collect();
        assert_eq!(steps, [1, 2, 3, 4, 1]);
        assert_eq!((0..3).map(|s| bars(100, Some(s))).collect::<Vec<_>>(), [4, 4, 4], "full stays full");
        assert_eq!((0..5).map(|s| bars(0, Some(s))).collect::<Vec<_>>(), [0, 1, 2, 3, 4]);
    }
}
