//! Everything the AcademyTyper view on the display needs from the game: the room and its
//! furniture, the student's art, and the game's names (in English, as in the app).

use desk_render::dorm;
use desk_render::scene::{Furniture, SceneArt};

use crate::game::{Subject, Tier, Upgrades};

// Game names (rooms, assignment sizes, subjects, ranks) stay English on the display, exactly as in
// the app (decided 2026-12-07); only the display's own labels and dates follow its language.

/// Room names, as the app writes them (from the game's list of locations).
pub fn room_name(id: &str) -> String {
    let (_, name, _) = crate::game::LOCATIONS.iter().find(|(l, _, _)| *l == id).unwrap_or(&crate::game::LOCATIONS[0]);
    name.to_uppercase()
}

/// Where the desk stands in each room (as in src/scene.ts).
pub fn desk_x(room: &str) -> i32 {
    if room == "office" { 4 } else { 60 }
}

/// Assignment sizes, as the app writes them (src/names.ts).
pub fn tier_name(t: Tier) -> &'static str {
    match t {
        Tier::LessonNotes => "LESSON NOTES",
        Tier::HomeworkScroll => "HOMEWORK SCROLL",
        Tier::Essay => "ESSAY",
        Tier::SpellTreatise => "SPELL TREATISE",
        Tier::Spellbook => "SPELLBOOK",
        Tier::Grimoire => "GRIMOIRE",
        Tier::MagnumOpus => "MAGNUM OPUS",
    }
}

/// Subjects, as the app writes them.
pub fn subject_name(s: Subject) -> &'static str {
    match s {
        Subject::Abjuration => "ABJURATION",
        Subject::Alchemy => "ALCHEMY",
        Subject::Conjuration => "CONJURATION",
        Subject::Divination => "DIVINATION",
        Subject::Enchantment => "ENCHANTMENT",
        Subject::Evocation => "EVOCATION",
        Subject::Illusion => "ILLUSION",
        Subject::Necromancy => "NECROMANCY",
        Subject::Sorcery => "SORCERY",
        Subject::Transmutation => "TRANSMUTATION",
    }
}

/// The art for the room shown: background, furniture (dorm only), the character's desk sprites.
/// `load` reads a sprite by its path under public/ ("sprites/characters/aster_idle.png").
pub fn scene_art(room: &str, character: &str, upgrades: &Upgrades, mut load: impl FnMut(&str) -> Option<desk_render::sprite::Sprite>) -> SceneArt {
    let desk = |pose: &str| format!("sprites/characters/{character}_{pose}.png");
    let mut furniture = Vec::new();
    if room == "dorm" {
        for p in dorm::pieces_at([upgrades.quill, upgrades.insight, upgrades.capacity]) {
            if let Some(sprite) = load(&format!("sprites/furniture/{}.png", p.art)) {
                furniture.push(Furniture { sprite, x: p.x, bottom: p.bottom, front: p.front });
            }
        }
    }
    let room_art = load(&format!("sprites/locations/{room}.png"));
    // Characters without art yet fall back to the apprentice, as in the app.
    let mut sprite_or_apprentice = |pose: &str| load(&desk(pose)).or_else(|| load(&format!("sprites/characters/apprentice_{pose}.png")));
    let (typing, idle, sleeping) = (sprite_or_apprentice("typing"), sprite_or_apprentice("idle"), sprite_or_apprentice("sleeping"));
    SceneArt { room: room_art, typing, idle, sleeping, furniture, desk_x: desk_x(room), snow: desk_render::scene::snows(character) }
}
