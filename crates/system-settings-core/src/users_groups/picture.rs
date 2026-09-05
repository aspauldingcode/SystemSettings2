//! Users & Groups Edit Picture sheet (`CNAvatarViewController`).
//!
//! Settings English sources: Memoji, Emoji, Monogram, Camera, Photos,
//! Suggestions. Stock Memoji ids are `AVTAnimoji animojiNames` (Tahoe grid
//! order). Classic suggestions are `/Library/User Pictures/*/*.heic`.
//! Save commits `ADMUser setPicture:` / `setPicturePath:`.

use std::fs;
use std::path::Path;
use std::sync::OnceLock;

use crate::{Error, Result};

use super::run_helper;

/// ContactsUI `CN_PHOTO_*` sidebar, Settings English.
pub const PICTURE_SOURCES: &[&str] = &[
    "memoji",
    "emoji",
    "monogram",
    "camera",
    "photos",
    "suggestions",
];

/// ContactsUI `CN_PHOTO_AX_COLOR_*` style tokens.
pub const PICTURE_STYLES: &[&str] = &[
    "gray",
    "blue",
    "purple",
    "pink",
    "red",
    "orange",
    "yellow",
    "green",
    "cyan",
    "magenta",
    "greenish-cyan",
    "dark-gray",
    "grayish-cyan",
    "grayish-purple",
    "grayish-green",
    "grayish-orange",
    "cyan-blue",
    "tan",
];

/// `+[AVTAnimoji animojiNames]` — same order as the live Memoji grid.
pub const MEMOJI_CHARACTERS: &[&str] = &[
    "mouse", "octopus", "cow", "giraffe", "shark", "owl", "boar", "monkey", "robot", "cat", "dog",
    "alien", "fox", "poo", "pig", "panda", "rabbit", "chicken", "unicorn", "lion", "dragon",
    "skull", "bear", "tiger", "koala", "trex", "ghost",
];

const USER_PICTURES: &str = "/Library/User Pictures";

static GALLERY: OnceLock<Vec<PictureTile>> = OnceLock::new();
static SUGGESTION_OPTS: OnceLock<&'static [&'static str]> = OnceLock::new();

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PictureTile {
    pub id: String,
    pub label: String,
    pub section: String,
    pub path: String,
}

pub fn picture_gallery() -> Vec<PictureTile> {
    GALLERY.get_or_init(scan_gallery).clone()
}

fn scan_gallery() -> Vec<PictureTile> {
    let root = Path::new(USER_PICTURES);
    let mut tiles = Vec::new();
    let Ok(sections) = fs::read_dir(root) else {
        return tiles;
    };
    for section in sections.flatten() {
        let name = section.file_name();
        let section_name = name.to_string_lossy();
        if section_name.starts_with('.') || section_name == "Dendritic" {
            continue;
        }
        let Ok(files) = fs::read_dir(section.path()) else {
            continue;
        };
        for file in files.flatten() {
            let path = file.path();
            let ext = path
                .extension()
                .and_then(|ext| ext.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if !matches!(
                ext.as_str(),
                "heic" | "jpg" | "jpeg" | "png" | "tif" | "tiff"
            ) {
                continue;
            }
            let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
            let id = suggestion_id(&section_name, stem);
            tiles.push(PictureTile {
                id,
                label: stem.to_string(),
                section: section_name.to_string(),
                path: path.to_string_lossy().into_owned(),
            });
        }
    }
    tiles.sort_by(|a, b| a.section.cmp(&b.section).then(a.label.cmp(&b.label)));
    tiles
}

pub fn picture_suggestion_options() -> &'static [&'static str] {
    *SUGGESTION_OPTS.get_or_init(|| {
        let leaked: Vec<&'static str> = picture_gallery()
            .into_iter()
            .map(|tile| &*Box::leak(tile.id.into_boxed_str()))
            .collect();
        Box::leak(leaked.into_boxed_slice())
    })
}

pub fn picture_source(path: &str) -> &'static str {
    let path = path.trim();
    if path.is_empty() {
        return "—";
    }
    if path.starts_with(USER_PICTURES) && !path.contains("/Dendritic/") {
        "suggestions"
    } else if path.contains("ss2-picture-") && path.contains("emoji") {
        "emoji"
    } else {
        "photos"
    }
}

pub fn apply_field(user: &str, key: &str, next: &str) -> Result<()> {
    match key {
        "picture" | "picture-photos" | "picture-camera" => set_path(user, next),
        "picture-suggestion" => set_suggestion(user, next),
        "picture-emoji" => set_glyph(user, "picture-emoji", next),
        "picture-monogram" => set_glyph(user, "picture-monogram", next),
        "picture-memoji" => set_memoji(user, next),
        "picture-source" => {
            if PICTURE_SOURCES.contains(&next) {
                Ok(())
            } else {
                Err(Error::Unsupported(
                    "memoji|emoji|monogram|camera|photos|suggestions",
                ))
            }
        }
        _ => Err(Error::Unsupported("users-groups picture field")),
    }
}

fn set_path(user: &str, path: &str) -> Result<()> {
    let path = path.trim();
    if path.is_empty() || path == "—" || path == "run" {
        return Err(Error::Unsupported("picture path"));
    }
    if let Some(id) = path.strip_prefix("suggestion:") {
        return set_suggestion(user, id);
    }
    run_helper(&["picture-set", user, path])
}

fn set_suggestion(user: &str, id: &str) -> Result<()> {
    let tile = picture_gallery()
        .into_iter()
        .find(|tile| tile.id == id)
        .ok_or(Error::Unsupported("unknown picture-suggestion"))?;
    run_helper(&["picture-set", user, &tile.path])
}

fn set_glyph(user: &str, cmd: &str, spec: &str) -> Result<()> {
    let (glyph, style) = split_style(spec)?;
    if !PICTURE_STYLES.contains(&style.as_str()) {
        return Err(Error::Unsupported("picture style"));
    }
    run_helper(&[cmd, user, &glyph, &style])
}

fn set_memoji(_user: &str, id: &str) -> Result<()> {
    if !MEMOJI_CHARACTERS.contains(&id) {
        return Err(Error::Unsupported("unknown memoji"));
    }
    Err(Error::Unsupported(
        "Memoji Save needs AvatarKit sticker render; use picture-suggestion or picture-emoji",
    ))
}

fn split_style(spec: &str) -> Result<(String, String)> {
    let spec = spec.trim();
    if let Some((glyph, style)) = spec.rsplit_once(',') {
        Ok((glyph.to_string(), style.trim().to_ascii_lowercase()))
    } else {
        Ok((spec.to_string(), "blue".into()))
    }
}

fn suggestion_id(section: &str, stem: &str) -> String {
    format!("{}-{}", kebab(section), kebab(stem))
}

fn kebab(raw: &str) -> String {
    raw.chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() {
                ch.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect::<String>()
        .split('-')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suggestion_ids_are_kebab() {
        assert_eq!(
            suggestion_id("Animals", "Yellow Daisy"),
            "animals-yellow-daisy"
        );
        assert_eq!(suggestion_id("Sports", "8ball"), "sports-8ball");
    }

    #[test]
    fn memoji_grid_matches_avtanimoji() {
        assert_eq!(MEMOJI_CHARACTERS[0], "mouse");
        assert_eq!(MEMOJI_CHARACTERS[13], "poo");
        assert_eq!(MEMOJI_CHARACTERS[25], "trex");
        assert_eq!(MEMOJI_CHARACTERS.last().copied(), Some("ghost"));
    }
}
