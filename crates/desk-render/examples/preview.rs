//! Draws every screen with example data into PNG files, at 2x in the display's colours.
//! Run from crates/desk-render: cargo run --example preview [out dir] [cover.png]
//! (default out dir: target/desk-preview; the cover is optional and stays local)

use std::fs::File;
use std::io::BufWriter;
use std::path::{Path, PathBuf};

use desk_render::icons::Weather;
use desk_render::frame::Canvas;
use desk_render::scene::{Furniture, Pose, SceneArt};
use desk_render::sprite::Sprite;
use desk_render::*;

const PAPER: [u8; 3] = [0xc9, 0xcc, 0xc3];
const INK: [u8; 3] = [0x24, 0x27, 0x25];

/// A picture file as RGBA pixels.
fn rgba_png(path: &Path) -> Option<(usize, usize, Vec<u8>)> {
    let mut decoder = png::Decoder::new(File::open(path).ok()?);
    decoder.set_transformations(png::Transformations::EXPAND);
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).ok()?;
    let n = info.color_type.samples();
    let rgba = buf[..info.buffer_size()]
        .chunks_exact(n)
        .flat_map(|p| match n {
            4 => [p[0], p[1], p[2], p[3]],
            3 => [p[0], p[1], p[2], 255],
            2 => [p[0], p[0], p[0], p[1]],
            _ => [p[0], p[0], p[0], 255],
        })
        .collect();
    Some((info.width as usize, info.height as usize, rgba))
}

fn load_sprite(path: &Path) -> Option<Sprite> {
    let (w, h, rgba) = rgba_png(path)?;
    Some(Sprite::from_rgba(w as i32, h as i32, &rgba))
}

/// A picture file as grey (0 = black), for trying covers.
fn gray_png(path: &Path) -> Option<(usize, usize, Vec<u8>)> {
    let (w, h, rgba) = rgba_png(path)?;
    Some((w, h, rgba.chunks_exact(4).map(|p| ((p[0] as u32 * 30 + p[1] as u32 * 59 + p[2] as u32 * 11) / 100) as u8).collect()))
}

fn save(frame: &Frame, path: &Path) {
    let scale = 2;
    let (w, h) = (WIDTH as u32 * scale, HEIGHT as u32 * scale);
    let mut data = Vec::with_capacity((w * h * 3) as usize);
    for y in 0..h {
        for x in 0..w {
            let ink = frame.get((x / scale) as i32, (y / scale) as i32);
            data.extend_from_slice(if ink { &INK } else { &PAPER });
        }
    }
    let mut enc = png::Encoder::new(BufWriter::new(File::create(path).unwrap()), w, h);
    enc.set_color(png::ColorType::Rgb);
    enc.write_header().unwrap().write_image_data(&data).unwrap();
    println!("wrote {}", path.display());
}

fn main() {
    let out: PathBuf = std::env::args().nth(1).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("target/desk-preview"));
    std::fs::create_dir_all(&out).unwrap();
    let sprites = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../public/sprites/characters");
    let idle = load_sprite(&sprites.join("aster_idle.png"));
    let sleeping = load_sprite(&sprites.join("aster_sleeping.png"));

    let today = Date::new(2026, 12, 6);
    let common = |lang, hour, battery| Common { lang, now: DateTime { date: today, hour, minute: 47 }, battery, charging: None, offline: false };

    let clock_data = |lang, hour: u8, night: bool, battery, kind| ClockData {
        common: common(lang, hour, battery),
        nickname: "Alex".into(),
        night,
        weather: Some(WeatherNow { kind, temp: 9, high: 12, low: 6 }),
        room: Some((214, 48)),
        words_today: 1234,
        daily_goal: 2000,
        character: if night { sleeping.clone() } else { idle.clone() },
        snow: None,
    };
    save(&clock(&clock_data(Lang::De, 14, false, None, Weather::Clear)), &out.join("clock-de-day.png"));
    save(&clock(&clock_data(Lang::De, 23, true, Some(70), Weather::PartlyCloudy)), &out.join("clock-de-night.png"));
    save(&clock(&clock_data(Lang::En, 9, false, Some(30), Weather::ThunderRain)), &out.join("clock-en-storm.png"));
    save(&clock(&clock_data(Lang::De, 20, false, None, Weather::Snow)), &out.join("clock-de-snow.png"));
    // Without Wi-Fi: the crossed-out sign in the corner, next to the battery when there is one.
    let mut offline = clock_data(Lang::De, 14, false, Some(80), Weather::Cloudy);
    offline.common.offline = true;
    save(&clock(&offline), &out.join("clock-de-offline.png"));

    let at = |days: i64, hour, minute, title: &str| Appointment { start: DateTime { date: add_days(today, days), hour, minute }, all_day: false, title: title.into() };
    let cal = |lang, titles: [&str; 8]| CalendarData {
        common: common(lang, 14, None),
        goal_days: vec![1, 2, 4],
        show_goals: true,
        appointments: vec![
            at(0, 18, 30, titles[0]), at(1, 9, 0, titles[1]), at(1, 15, 45, titles[2]), at(2, 19, 0, titles[3]),
            at(4, 12, 0, titles[4]), at(6, 10, 0, titles[5]), at(9, 17, 0, titles[6]), at(12, 20, 0, titles[7]),
        ],
    };
    save(&calendar(&cal(Lang::De, ["SPORT", "TEAMMEETING", "ZAHNARZT", "SPIELEABEND", "MITTAGESSEN MIT DEM TEAM", "GEBURTSTAGSBRUNCH", "PROJEKTABGABE", "KINO"])), &out.join("calendar-de.png"));
    save(&calendar(&cal(Lang::En, ["GYM", "TEAM MEETING", "DENTIST", "GAME NIGHT", "LUNCH WITH THE TEAM", "BIRTHDAY BRUNCH", "PROJECT DEADLINE", "CINEMA"])), &out.join("calendar-en.png"));

    // The AcademyTyper view: writing (A3), asleep (A2), and during a ritual.
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let furniture = |name: &str, x, bottom, front| load_sprite(&root.join(format!("public/sprites/furniture/{name}.png"))).map(|sprite| Furniture { sprite, x, bottom, front });
    let art = SceneArt {
        room: load_sprite(&root.join("public/sprites/locations/dorm.png")),
        typing: load_sprite(&sprites.join("aster_typing.png")),
        idle: idle.clone(),
        sleeping: sleeping.clone(),
        furniture: [furniture("rug", 92, 131, false), furniture("shelf_short", 146, 112, false), furniture("inkwell", 139, 104, true), furniture("globe", 56, 131, true)].into_iter().flatten().collect(),
        desk_x: 60,
        snow: false,
    };
    let academy_data = |pose, ritual| AcademyData {
        common: common(Lang::De, 14, None),
        room_name: "DORM ROOM".into(),
        art: art.clone(),
        pose,
        frame: 3,
        sky: SkyTime::at(14, 47, 0, 0),
        words_today: 1234,
        daily_goal: 2000,
        assignment: Some(Assignment { name: "ESSAY - CONJURATION".into(), words: 812, target: 1500 }),
        crowns: 340,
        rank: "MAGE".into(),
        next_rank: Some(("LOGOS MAGE".into(), 75_000)),
        rank_from: 20_000,
        lifetime: 23_456,
        ritual_left: ritual,
    };
    save(&academy(&academy_data(Pose::Writing, None)), &out.join("academy-writing.png"));
    save(&academy(&academy_data(Pose::Asleep, None)), &out.join("academy-asleep.png"));
    save(&academy(&academy_data(Pose::Writing, Some(42 * 60 + 13))), &out.join("academy-ritual.png"));
    // BOOT pressed during a ritual.
    let focus = ritual::focus(&ritual::FocusData { typing: None, frame: 0, left: 42 * 60 + 13, snow: None });
    save(&screens::notice(&focus, Lang::De.texts().ritual_busy), &out.join("ritual-busy-de.png"));
    save(&screens::notice(&focus, Lang::En.texts().ritual_busy), &out.join("ritual-busy-en.png"));
    // The window through the day: dawn, noon, dusk and midnight.
    for (hour, minute) in [(6, 0), (12, 0), (18, 0), (0, 0)] {
        let d = AcademyData { sky: SkyTime::at(hour, minute, 0, 0), ..academy_data(Pose::Writing, None) };
        save(&academy(&d), &out.join(format!("academy-sky-{hour:02}{minute:02}.png")));
    }
    // The focus ritual: focus screen, the screen after it, and the shockwave half way.
    {
        use desk_render::ritual::{self, FocusData};
        let typing = load_sprite(&sprites.join("apprentice_typing.png"));
        let focus = ritual::focus(&FocusData { typing: typing.clone(), frame: 2, left: 42 * 60 + 13, snow: None });
        save(&focus, &out.join("ritual-focus.png"));
        let lilian = load_sprite(&sprites.join("lilian_typing.png"));
        save(&ritual::focus(&FocusData { typing: lilian, frame: 2, left: 7, snow: Some(4_000) }), &out.join("ritual-focus-lilian.png"));
        let summary = ritual::example(DateTime { date: Date::new(2026, 12, 9), hour: 21, minute: 4 });
        let after_de = ritual::after(Lang::De, &summary);
        save(&after_de, &out.join("ritual-after-de.png"));
        save(&ritual::after(Lang::En, &summary), &out.join("ritual-after-en.png"));
        save(&ritual::shockwave(&focus, &after_de, ritual::WAVE_MS / 2), &out.join("ritual-wave-1.png"));
        save(&ritual::shockwave(&focus, &after_de, ritual::WAVE_MS + ritual::WAVE_PAUSE_MS + ritual::WAVE_MS / 2), &out.join("ritual-wave-2.png"));
    }
    // A new rank: moments of each rank's animation, and the card for a short and the longest name.
    {
        use desk_render::rankup::{DISSOLVE_MS, Occasion, rank_up, timing};
        let before = academy(&academy_data(Pose::Writing, None));
        let names = ["Apprentice", "Mage", "Logos mage", "Foundation mage", "Spirit manifestation mage", "Spirit unification mage", "Microcosm mage", "Oversoul mage", "Pinnacle mage"];
        for (level, name) in names.iter().enumerate().skip(1) {
            let t = timing(level, Occasion::NewRank);
            for k in 0..6 {
                let ms = DISSOLVE_MS + (t.card_at - DISSOLVE_MS) * k / 6;
                save(&rank_up(&before, Lang::En, level, name, ms, Occasion::NewRank), &out.join(format!("rankup-{level}-{k}.png")));
            }
            save(&rank_up(&before, Lang::En, level, name, t.animation_ms, Occasion::NewRank), &out.join(format!("rankup-{level}-card.png")));
        }
        save(&rank_up(&before, Lang::De, 2, "Logos mage", timing(2, Occasion::Start).animation_ms, Occasion::Start), &out.join("rankup-2-start-de.png"));
    }
    // Lilian with her snow, writing and on the clock.
    let lilian = SceneArt { typing: load_sprite(&sprites.join("lilian_typing.png")), idle: load_sprite(&sprites.join("lilian_idle.png")), sleeping: load_sprite(&sprites.join("lilian_sleeping.png")), snow: true, ..art.clone() };
    save(&academy(&AcademyData { art: lilian.clone(), ..academy_data(Pose::Writing, None) }), &out.join("academy-lilian.png"));
    save(&academy(&AcademyData { art: lilian.clone(), ..academy_data(Pose::Asleep, None) }), &out.join("academy-lilian-asleep.png"));
    save(&clock(&ClockData { character: lilian.idle.clone(), snow: Some(2_500), ..clock_data(Lang::De, 14, false, None, Weather::Snow) }), &out.join("clock-de-lilian.png"));

    // The music view, with a cover: the file given as the second argument (kept private), else a
    // grey ramp.
    let cover = std::env::args().nth(2).and_then(|p| gray_png(Path::new(&p))).unwrap_or_else(|| (256, 256, (0..256 * 256).map(|i| (i % 256) as u8).collect()));
    let (cw, ch, gray) = cover;
    let bitmap = desk_render::cover::dither(&desk_render::cover::square_gray(&gray, cw, ch, 200), 200);
    for (ms, name) in [(0, "music.png"), (6000, "music-scrolled.png")] {
        save(&music(&MusicData {
            common: common(Lang::De, 14, None),
            title: "Nachtschwärmer über den Dächern".into(),
            artist: "Die Beispielband".into(),
            playing: true,
            position: 83,
            length: 227,
            cover: Some(bitmap.clone()),
            shown_ms: ms,
        }), &out.join(name));
    }

    let apprentice = load_sprite(&sprites.join("apprentice_idle.png"));
    let screens = [
        (Status::Hello, "hello"),
        (Status::Install, "install"),
        (Status::Setup, "setup"),
        (Status::Connecting { network: "ZUHAUSE".into() }, "connecting"),
        (Status::Update { progress: 0.45 }, "update"),
    ];
    for (lang, code) in [(Lang::De, "de"), (Lang::En, "en")] {
        for (s, name) in &screens {
            let d = StatusData { common: common(lang, 14, None), status: s.clone(), character: apprentice.clone() };
            save(&status(&d), &out.join(format!("status-{name}-{code}.png")));
        }
    }
}
