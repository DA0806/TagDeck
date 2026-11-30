use crate::models::settings::KeyNotation;

#[derive(Debug, Clone, Copy)]
pub struct KeyDef {
    pub camelot: &'static str,
    pub open_key: &'static str,
    pub traditional: &'static str,
    pub aliases: &'static [&'static str],
}

pub const KEY_TABLE: &[KeyDef] = &[
    KeyDef { camelot: "1A", open_key: "6m", traditional: "Abm", aliases: &["abm", "g#m", "ab minor", "g# minor", "abmin", "g#min"] },
    KeyDef { camelot: "1B", open_key: "6d", traditional: "B", aliases: &["b", "bmaj", "b major", "cb", "cbmaj", "cb major"] },
    KeyDef { camelot: "2A", open_key: "7m", traditional: "Ebm", aliases: &["ebm", "d#m", "eb minor", "d# minor", "ebmin", "d#min"] },
    KeyDef { camelot: "2B", open_key: "7d", traditional: "F#", aliases: &["f#", "gb", "f#maj", "gbmaj", "f# major", "gb major"] },
    KeyDef { camelot: "3A", open_key: "8m", traditional: "Bbm", aliases: &["bbm", "a#m", "bb minor", "a# minor", "bbmin", "a#min"] },
    KeyDef { camelot: "3B", open_key: "8d", traditional: "Db", aliases: &["db", "c#", "dbmaj", "c#maj", "db major", "c# major"] },
    KeyDef { camelot: "4A", open_key: "9m", traditional: "Fm", aliases: &["fm", "f minor", "fmin", "e#m"] },
    KeyDef { camelot: "4B", open_key: "9d", traditional: "Ab", aliases: &["ab", "g#", "abmaj", "g#maj", "ab major", "g# major"] },
    KeyDef { camelot: "5A", open_key: "10m", traditional: "Cm", aliases: &["cm", "c minor", "cmin"] },
    KeyDef { camelot: "5B", open_key: "10d", traditional: "Eb", aliases: &["eb", "d#", "ebmaj", "d#maj", "eb major", "d# major"] },
    KeyDef { camelot: "6A", open_key: "11m", traditional: "Gm", aliases: &["gm", "g minor", "gmin"] },
    KeyDef { camelot: "6B", open_key: "11d", traditional: "Bb", aliases: &["bb", "a#", "bbmaj", "a#maj", "bb major", "a# major"] },
    KeyDef { camelot: "7A", open_key: "12m", traditional: "Dm", aliases: &["dm", "d minor", "dmin"] },
    KeyDef { camelot: "7B", open_key: "12d", traditional: "F", aliases: &["f", "fmaj", "f major", "e#"] },
    KeyDef { camelot: "8A", open_key: "1m", traditional: "Am", aliases: &["am", "a minor", "amin"] },
    KeyDef { camelot: "8B", open_key: "1d", traditional: "C", aliases: &["c", "cmaj", "c major"] },
    KeyDef { camelot: "9A", open_key: "2m", traditional: "Em", aliases: &["em", "e minor", "emin", "fbm"] },
    KeyDef { camelot: "9B", open_key: "2d", traditional: "G", aliases: &["g", "gmaj", "g major"] },
    KeyDef { camelot: "10A", open_key: "3m", traditional: "Bm", aliases: &["bm", "b minor", "bmin", "cbm"] },
    KeyDef { camelot: "10B", open_key: "3d", traditional: "D", aliases: &["d", "dmaj", "d major"] },
    KeyDef { camelot: "11A", open_key: "4m", traditional: "F#m", aliases: &["f#m", "gbm", "f# minor", "gb minor", "f#min", "gbmin"] },
    KeyDef { camelot: "11B", open_key: "4d", traditional: "A", aliases: &["a", "amaj", "a major"] },
    KeyDef { camelot: "12A", open_key: "5m", traditional: "C#m", aliases: &["c#m", "dbm", "c# minor", "db minor", "c#min", "dbmin"] },
    KeyDef { camelot: "12B", open_key: "5d", traditional: "E", aliases: &["e", "emaj", "e major", "fb"] },
];

pub fn lookup_key(raw: &str) -> Option<&'static KeyDef> {
    let cleaned = raw
        .trim()
        .to_lowercase()
        .replace('♯', "#")
        .replace('♭', "b")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");

    if cleaned.is_empty() {
        return None;
    }

    let stripped = cleaned.strip_prefix('0').unwrap_or(&cleaned);

    KEY_TABLE.iter().find(|k| {
        k.camelot.eq_ignore_ascii_case(&cleaned)
            || k.camelot.eq_ignore_ascii_case(stripped)
            || k.open_key.eq_ignore_ascii_case(&cleaned)
            || k.open_key.eq_ignore_ascii_case(stripped)
            || k.traditional.eq_ignore_ascii_case(&cleaned)
            || k.aliases.iter().any(|a| *a == cleaned)
    })
}

pub fn format_key(raw: &str, notation: KeyNotation) -> String {
    match lookup_key(raw) {
        Some(def) => match notation {
            KeyNotation::Traditional => def.traditional.to_string(),
            KeyNotation::Camelot => def.camelot.to_string(),
            KeyNotation::OpenKey => def.open_key.to_string(),
        },
        None => raw.trim().to_string(),
    }
}
