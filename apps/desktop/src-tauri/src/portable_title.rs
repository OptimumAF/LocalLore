//! Creator definition transfer. The format has no session or workspace fields.

use crate::{archive, exports, lease::WindowLease, WorkspaceState};
use locallore::story_authoring::{CreatorKindV1, CreatorRulesV1};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    fs::{File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::Mutex,
};
use tauri::{State, WebviewWindow};

const FORMAT: &str = "locallore-creator-title";
const LEGACY_VERSION: u32 = 1;
const PUBLICATION_VERSION: u32 = 2;
const CREATOR_ID_VERSION: u32 = 3;
const ENDING_LINKS_VERSION: u32 = 4;
const MAX_ENDING_LINKS: usize = 8;
const EXTENSION: &str = "locallore-title";
const MAX_FILE_BYTES: usize = 512 * 1024;
const MAX_PORTRAIT_BYTES: usize = 240_000;
const MAX_SCENE_IMAGES: usize = 4;
const MAX_SCENE_IMAGE_BYTES: usize = 240_000;
const PORTRAIT_PREFIX: &str = "data:image/webp;base64,";
static PICKER: Mutex<()> = Mutex::new(());

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Definition {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    publication: Option<Publication>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    ending_links: Vec<EndingLink>,
    kind: CreatorKindV1,
    title: String,
    description: String,
    character_name: String,
    persona: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    confidence: Option<String>,
    opening: String,
    place: String,
    world: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    shared_world: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    portrait: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    scene_images: Vec<SceneImage>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    cast_directory: Vec<CastEntry>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    supporting_character: Option<SupportingCharacter>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    ensemble: Vec<SupportingCharacter>,
    #[serde(
        default,
        rename = "creator_rules",
        skip_serializing_if = "Option::is_none"
    )]
    creator_rules: Option<CreatorRulesV1>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Publication {
    title_id: String,
    edition: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    creator: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    creator_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    language: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    genre: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    advisories: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    credits: Option<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct CastEntry {
    name: String,
    role: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    portrait: Option<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SceneImage {
    id: String,
    label: String,
    src: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SupportingCharacter {
    pub(crate) name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) portrait: Option<String>,
    pub(crate) persona: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) confidence: Option<String>,
    pub(crate) place: String,
    pub(crate) opening: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct TitleFile {
    format: String,
    version: u32,
    definition: Definition,
}

#[derive(Serialize)]
pub(crate) struct TitleImport {
    definition: Definition,
    key: String,
}

#[derive(Serialize)]
pub(crate) struct ArchiveTitleEdition {
    number: u32,
    key: String,
}

fn canonical_line(text: &str, max_chars: usize, max_bytes: usize) -> bool {
    !text.is_empty()
        && text.len() <= max_bytes
        && text.chars().count() <= max_chars
        && text.trim() == text
        && !text.contains("  ")
        && !text.chars().any(|c| {
            (c.is_whitespace() && c != ' ')
                || c.is_control()
                || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{feff}')
        })
}

fn base64_value(byte: u8) -> Option<u8> {
    match byte {
        b'A'..=b'Z' => Some(byte - b'A'),
        b'a'..=b'z' => Some(byte - b'a' + 26),
        b'0'..=b'9' => Some(byte - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    }
}

// Portrait data URLs use standard, padded Base64. The caller caps the input.
fn portrait_bytes(encoded: &str) -> Option<Vec<u8>> {
    if !encoded.len().is_multiple_of(4) {
        return None;
    }
    let groups = encoded.len() / 4;
    let mut decoded = Vec::with_capacity(groups * 3);
    for (index, quartet) in encoded.as_bytes().chunks_exact(4).enumerate() {
        let first = base64_value(quartet[0])?;
        let second = base64_value(quartet[1])?;
        decoded.push(first << 2 | second >> 4);

        let last = index + 1 == groups;
        if last && quartet[2..] == *b"==" && second & 15 == 0 {
            break;
        }
        let third = base64_value(quartet[2])?;
        decoded.push(second << 4 | third >> 2);
        if last && quartet[3] == b'=' && third & 3 == 0 {
            break;
        }
        decoded.push(third << 6 | base64_value(quartet[3])?);
    }
    Some(decoded)
}

fn check_portrait(value: &str) -> Result<(), &'static str> {
    if value.len() > MAX_PORTRAIT_BYTES {
        return Err("InvalidTitlePortrait");
    }
    let encoded = value
        .strip_prefix(PORTRAIT_PREFIX)
        .ok_or("InvalidTitlePortrait")?;
    let bytes = portrait_bytes(encoded).ok_or("InvalidTitlePortrait")?;
    let size = bytes.get(4..8).ok_or("InvalidTitlePortrait")?;
    let riff_size = u32::from_le_bytes(size.try_into().map_err(|_| "InvalidTitlePortrait")?);
    if !bytes.starts_with(b"RIFF")
        || bytes.get(8..12) != Some(b"WEBP")
        || u64::from(riff_size) + 8 != bytes.len() as u64
        || !bounded_webp(&bytes[12..])
    {
        return Err("InvalidTitlePortrait");
    }
    Ok(())
}

fn check_cast_portrait(value: &str) -> Result<(), &'static str> {
    if matches!(
        value.strip_prefix('/').unwrap_or(value),
        "media/ada.webp"
            | "media/finn.webp"
            | "media/mira.webp"
            | "media/sable.webp"
            | "media/nell.webp"
            | "media/oren.webp"
            | "media/rowan.webp"
    ) {
        return Ok(());
    }
    check_portrait(value)
}

fn bounded_webp(mut chunks: &[u8]) -> bool {
    const COLOR_PROFILE: u8 = 0x20;
    const TRANSPARENCY: u8 = 0x10;
    const MAX_PROFILE_BYTES: usize = 16 * 1024;
    let mut image = false;
    let mut extended = None;
    let mut color_profile = false;
    let mut alpha = false;
    while let Some(header) = chunks.get(..8) {
        let size = u32::from_le_bytes(header[4..8].try_into().unwrap()) as usize;
        let Some(payload) = chunks[8..].get(..size) else {
            return false;
        };
        match &header[..4] {
            b"VP8X" if extended.is_none() && !image && size == 10 => {
                let flags = payload[0];
                if flags & !(COLOR_PROFILE | TRANSPARENCY) != 0 {
                    return false;
                }
                let width = u32::from_le_bytes([payload[4], payload[5], payload[6], 0]);
                let height = u32::from_le_bytes([payload[7], payload[8], payload[9], 0]);
                if width >= 600 || height >= 600 {
                    return false;
                }
                extended = Some(flags);
            }
            b"ICCP"
                if extended.is_some_and(|flags| flags & COLOR_PROFILE != 0)
                    && !color_profile
                    && !alpha
                    && !image
                    && (128..=MAX_PROFILE_BYTES).contains(&size) =>
            {
                // Chromium's canvas encoder includes an sRGB ICC profile.
                let declared = u32::from_be_bytes(payload[..4].try_into().unwrap());
                if declared as usize != size || &payload[36..40] != b"acsp" {
                    return false;
                }
                color_profile = true;
            }
            b"ALPH"
                if extended.is_some_and(|flags| flags & TRANSPARENCY != 0)
                    && !alpha
                    && !image
                    && size >= 1 =>
            {
                alpha = true;
            }
            b"VP8 " if !image && size >= 10 && payload[3..6] == [0x9d, 0x01, 0x2a] => {
                let width = u16::from_le_bytes([payload[6], payload[7]]) & 0x3fff;
                let height = u16::from_le_bytes([payload[8], payload[9]]) & 0x3fff;
                if !(1..=600).contains(&width) || !(1..=600).contains(&height) {
                    return false;
                }
                image = true;
            }
            b"VP8L" if !image && !alpha && size >= 5 && payload[0] == 0x2f => {
                let dimensions = u32::from_le_bytes(payload[1..5].try_into().unwrap());
                if dimensions & 0x3fff >= 600 || (dimensions >> 14) & 0x3fff >= 600 {
                    return false;
                }
                image = true;
            }
            _ => return false,
        }
        let Some(rest) = chunks.get(8 + size + size % 2..) else {
            return false;
        };
        chunks = rest;
    }
    image
        && chunks.is_empty()
        && extended.is_some_and(|flags| flags & COLOR_PROFILE != 0) == color_profile
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct EndingLink {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    source_title_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    source_edition: Option<u32>,
    source_edition_key: String,
    source_ending_id: String,
    opening_id: String,
}

fn public_title_id(value: &str) -> bool {
    value.len() == 32
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn authored_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 32
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

impl Definition {
    fn file_version(&self) -> u32 {
        if !self.ending_links.is_empty() {
            return ENDING_LINKS_VERSION;
        }
        match &self.publication {
            Some(meta) if meta.creator_id.is_some() => CREATOR_ID_VERSION,
            Some(_) => PUBLICATION_VERSION,
            None => LEGACY_VERSION,
        }
    }

    fn validate(&self) -> Result<(), String> {
        let field = |name: &str, value: &str, chars, bytes| {
            if canonical_line(value, chars, bytes) {
                Ok(())
            } else {
                Err(format!("TitleField: {name} must be a nonempty single line of at most {chars} characters and {bytes} UTF-8 bytes, with single spaces between words."))
            }
        };
        if let Some(meta) = &self.publication {
            if let Some(id) = &meta.creator_id {
                if id.len() != 32
                    || !id
                        .bytes()
                        .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
                {
                    return Err("TitleField: publication.creatorId must be a 32-digit lower-case hexadecimal public identifier.".into());
                }
            }
            if meta.title_id.len() != 32
                || !meta
                    .title_id
                    .bytes()
                    .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
            {
                return Err("TitleField: publication.titleId must be a 32-digit lower-case hexadecimal Studio title identifier.".into());
            }
            if !(1..=1_000_000).contains(&meta.edition) {
                return Err(
                    "TitleField: publication.edition must be between 1 and 1000000.".into(),
                );
            }
            if let Some(creator) = &meta.creator {
                field("publication.creator", creator, 48, 128)?;
            }
            for (name, value, characters, bytes) in [
                ("publication.language", &meta.language, 48, 128),
                ("publication.genre", &meta.genre, 48, 128),
                ("publication.advisories", &meta.advisories, 160, 320),
                ("publication.credits", &meta.credits, 240, 480),
            ] {
                if let Some(text) = value {
                    field(name, text, characters, bytes)?;
                }
            }
        }
        if !self.ending_links.is_empty() {
            if self.kind != CreatorKindV1::Story
                || self.publication.is_none()
                || self.ending_links.len() > MAX_ENDING_LINKS
            {
                return Err(
                    "TitleField: endingLinks requires a published story and at most eight links."
                        .into(),
                );
            }
            let mut keys = std::collections::BTreeSet::new();
            for link in &self.ending_links {
                let source_publication_valid = match (&link.source_title_id, link.source_edition) {
                    (None, None) => true,
                    (Some(id), Some(edition)) => {
                        public_title_id(id)
                            && (1..=1_000_000).contains(&edition)
                            && self
                                .publication
                                .as_ref()
                                .is_some_and(|own| &own.title_id != id)
                    }
                    _ => false,
                };
                if !source_publication_valid
                    || !public_title_id(&link.source_edition_key)
                    || !authored_id(&link.source_ending_id)
                {
                    return Err(
                        "TitleField: endingLinks contains an invalid source edition or ending ID."
                            .into(),
                    );
                }
                if !self.creator_rules.as_ref().is_some_and(|rules| {
                    rules
                        .alternate_openings
                        .iter()
                        .any(|opening| opening.id == link.opening_id)
                }) {
                    return Err(
                        "TitleField: endingLinks must point to alternate openings in this title."
                            .into(),
                    );
                }
                if !keys.insert((&link.source_edition_key, &link.source_ending_id)) {
                    return Err(
                        "TitleField: endingLinks may map a source edition and ending only once."
                            .into(),
                    );
                }
            }
        }
        if self.kind == CreatorKindV1::Character && self.title != self.character_name {
            return Err(
                "TitleField: characterName must match the title of a standalone character.".into(),
            );
        }
        if self.shared_world && self.supporting_character.is_none() {
            return Err("TitleField: sharedWorld requires a supportingCharacter.".into());
        }
        for (name, value, chars, bytes) in [
            ("title", &self.title, 80, 320),
            ("description", &self.description, 240, 480),
            ("characterName", &self.character_name, 40, 160),
            ("persona", &self.persona, 280, 512),
            ("opening", &self.opening, 400, 512),
            ("place", &self.place, 48, 192),
            ("world", &self.world, 400, 512),
        ] {
            field(name, value, chars, bytes)?;
        }
        if let Some(fact) = &self.confidence {
            field("confidence", fact, 240, 480)?;
        }
        if let Some(portrait) = &self.portrait {
            check_cast_portrait(portrait)?;
        }
        if self.ensemble.len() > 4
            || (!self.ensemble.is_empty() && self.supporting_character.is_none())
        {
            return Err("TitleField: ensemble allows up to four members and requires a supportingCharacter.".into());
        }
        let mut names = BTreeSet::from([self.character_name.to_lowercase()]);
        let mut places = BTreeSet::from([self.place.as_str()]);
        for (index, character) in self
            .supporting_character
            .iter()
            .chain(&self.ensemble)
            .enumerate()
        {
            let prefix = if index == 0 {
                "supportingCharacter".to_owned()
            } else {
                format!("ensemble[{}]", index - 1)
            };
            if let Some(portrait) = &character.portrait {
                check_cast_portrait(portrait).map_err(|_| {
                    format!("TitleField: {prefix}.portrait must be a supported WebP portrait.")
                })?;
            }
            if self.kind != CreatorKindV1::Story {
                return Err(format!(
                    "TitleField: {prefix} is available only on a story."
                ));
            }
            if !names.insert(character.name.to_lowercase()) {
                return Err(format!(
                    "TitleField: {prefix}.name duplicates another cast member."
                ));
            }
            for (name, value, chars, bytes) in [
                ("name", &character.name, 40, 160),
                ("persona", &character.persona, 280, 512),
                ("place", &character.place, 48, 192),
            ] {
                field(&format!("{prefix}.{name}"), value, chars, bytes)?;
            }
            if let Some(fact) = &character.confidence {
                field(&format!("{prefix}.confidence"), fact, 240, 480)?;
            }
            if !character.opening.is_empty() || !places.contains(character.place.as_str()) {
                field(&format!("{prefix}.opening"), &character.opening, 400, 512)?;
            }
            places.insert(character.place.as_str());
        }
        if places.len() > 4 {
            return Err("TitleField: cast locations allow at most four distinct places.".into());
        }
        if !self.cast_directory.is_empty() {
            if self.kind != CreatorKindV1::Story || self.cast_directory.len() > 32 {
                return Err(
                    "TitleField: castDirectory is limited to 32 profiles on a story.".into(),
                );
            }

            let mut art_bytes = 0;
            for (i, member) in self.cast_directory.iter().enumerate() {
                field(&format!("castDirectory[{i}].name"), &member.name, 40, 160)?;
                field(&format!("castDirectory[{i}].role"), &member.role, 160, 480)?;
                if !names.insert(member.name.to_lowercase()) {
                    return Err(format!(
                        "TitleField: castDirectory[{i}].name duplicates another cast member."
                    ));
                }
                if let Some(portrait) = &member.portrait {
                    art_bytes += portrait.len();
                    if art_bytes > 200_000 {
                        return Err("TitleField: castDirectory portraits together must fit in 200000 encoded bytes.".into());
                    }
                    check_cast_portrait(portrait).map_err(|_|format!("TitleField: castDirectory[{i}].portrait must be a supported WebP portrait."))?;
                }
            }
        }
        if self.scene_images.len() > MAX_SCENE_IMAGES
            || self
                .scene_images
                .iter()
                .map(|image| image.src.len())
                .sum::<usize>()
                > MAX_SCENE_IMAGE_BYTES
        {
            return Err(format!("TitleField: sceneImages allows up to {MAX_SCENE_IMAGES} images totaling {MAX_SCENE_IMAGE_BYTES} encoded bytes."));
        }
        let mut image_ids = BTreeSet::new();
        for (i, image) in self.scene_images.iter().enumerate() {
            if !(1..=32).contains(&image.id.len())
                || !image
                    .id
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
                || !image_ids.insert(image.id.as_str())
            {
                return Err(format!("TitleField: sceneImages[{i}].id must be unique, with 1–32 letters, digits, hyphens or underscores."));
            }
            field(&format!("sceneImages[{i}].label"), &image.label, 40, 120)?;
            check_portrait(&image.src).map_err(|_| format!("TitleField: sceneImages[{i}].src requires an embedded WebP up to 600 × 600 pixels."))?;
        }
        if let Some(rules) = &self.creator_rules {
            rules
                .validate_for_creator()
                .map_err(|issue| format!("TitleField: {issue}"))?;
            if rules.required_cast()
                > 1 + usize::from(self.supporting_character.is_some()) + self.ensemble.len()
            {
                return Err(
                    "TitleField: creator_rules refers to a speaking role missing from this cast."
                        .into(),
                );
            }
            if rules.image_ids().any(|id| !image_ids.contains(id)) {
                return Err(
                    "TitleField: creator_rules references an image ID missing from sceneImages."
                        .into(),
                );
            }
        }
        Ok(())
    }
}

// Early illustrated editions stored their full-resolution cover in the
// scene list, including in local campaigns. Use a reviewed Studio-scale
// copy for these exact images, even when exporting without a renderer.
// Never trust a title name, local identifier or claim of bundled origin.
fn portable_scene_art(definition: &mut Definition) {
    if definition.scene_images.len() > MAX_SCENE_IMAGES {
        return;
    }
    for image in &mut definition.scene_images {
        if image.src.len() > MAX_PORTRAIT_BYTES || check_portrait(&image.src).is_ok() {
            continue;
        }
        let digest = locallore::inspection::sha256(image.src.as_bytes());
        let copies: std::collections::BTreeMap<&str, &str> = serde_json::from_str(include_str!(
            "../../../../content/stories/portable-artwork.json"
        ))
        .expect("reviewed scene artwork");
        if let Some(copy) = copies.get(digest.as_str()) {
            image.src = copy.to_string();
        }
    }
}

pub(crate) fn encode(mut definition: Definition) -> Result<Vec<u8>, String> {
    portable_scene_art(&mut definition);
    definition.validate()?;
    let mut bytes = serde_json::to_vec_pretty(&TitleFile {
        format: FORMAT.into(),
        version: definition.file_version(),
        definition,
    })
    .map_err(|_| "InvalidTitleFile")?;
    bytes.push(b'\n');
    if bytes.len() > MAX_FILE_BYTES {
        return Err("TitleFileTooLarge".into());
    }
    Ok(bytes)
}

fn decode(bytes: &[u8]) -> Result<TitleImport, String> {
    if bytes.len() > MAX_FILE_BYTES {
        return Err("TitleFileTooLarge".into());
    }
    #[derive(Deserialize)]
    struct Header {
        format: String,
        version: u32,
    }
    let header: Header = serde_json::from_slice(bytes).map_err(|_| "InvalidTitleFile")?;
    if header.format != FORMAT {
        return Err("InvalidTitleFile".into());
    }
    if !matches!(
        header.version,
        LEGACY_VERSION | PUBLICATION_VERSION | CREATOR_ID_VERSION | ENDING_LINKS_VERSION
    ) {
        return Err("UnsupportedTitleVersion".into());
    }
    let mut file: TitleFile = serde_json::from_slice(bytes).map_err(|error| {
        let message = error.to_string();
        for (prefix, explanation) in [
            ("missing field `", "Missing required field"),
            ("unknown field `", "Unsupported field"),
        ] {
            if let Some((name, _)) = message.strip_prefix(prefix).and_then(|value| value.split_once('`')) {
                if !name.is_empty() && name.len() <= 64 && name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_') {
                    return format!("TitleField: {explanation} {name} near line {}, column {}.", error.line(), error.column());
                }
            }
        }
        format!("TitleField: Check the title schema near line {}, column {} for an unknown, missing or incorrectly typed field.", error.line(), error.column())
    })?;
    portable_scene_art(&mut file.definition);
    file.definition.validate()?;
    if file.version != file.definition.file_version() {
        return Err("TitleField: version 1 requires no publication metadata, version 2 requires publication without a public creator ID, version 3 requires publication.creatorId, and version 4 requires endingLinks.".into());
    }
    let key = edition_key(&file.definition)?;
    Ok(TitleImport {
        definition: file.definition,
        key,
    })
}

// Use the same canonical identity for a Studio publication and a file import.
fn edition_key(definition: &Definition) -> Result<String, String> {
    let version = definition.file_version();
    let mut identity = format!("locallore/import-creator-title/v{version}\0").into_bytes();
    let encoded = if version == LEGACY_VERSION {
        serde_json::to_vec(definition)
    } else {
        let mut value = serde_json::to_value(definition).map_err(|_| "InvalidTitleFile")?;
        value.sort_all_objects();
        serde_json::to_vec(&value)
    };
    identity.extend(encoded.map_err(|_| "InvalidTitleFile")?);
    Ok(locallore::inspection::sha256(&identity)[..32].to_owned())
}

pub(crate) fn checked_edition_key(definition: Definition) -> Result<String, String> {
    // Identity is available only for a definition that could be exported.
    decode(&encode(definition)?).map(|title| title.key)
}

pub(crate) fn archive_title_edition(file: &str) -> Result<Option<ArchiveTitleEdition>, String> {
    let TitleImport { definition, key } = decode(file.as_bytes())?;
    Ok(definition
        .publication
        .map(|publication| ArchiveTitleEdition {
            number: publication.edition,
            key,
        }))
}

// A save's playable definition always comes from the accepted Studio seed. The
// matching catalog entry supplies only the presentation fields absent from it.
fn definition_with_media(
    seed: &locallore::contracts::Seed,
    story_title: &str,
    media: &serde_json::Value,
    cast_art: Option<&serde_json::Value>,
) -> Option<Definition> {
    let origin = crate::creator_recovery::from_seed(seed.clone(), story_title, 0)?;
    let mut origin = serde_json::to_value(origin).ok()?;
    let definition = origin.as_object_mut()?;
    for transient in [
        "id",
        "scope",
        "revision",
        "speaker",
        "placeId",
        "supportingSpeaker",
        "supportingPlaceId",
        "ensembleCast",
    ] {
        definition.remove(transient);
    }
    definition
        .entry("kind")
        .or_insert(serde_json::json!("story"));
    for field in ["portrait", "castDirectory", "sceneImages", "publication"] {
        if let Some(value) = media.get(field) {
            definition.insert(field.to_owned(), value.clone());
        }
    }
    if let Some(lead) = cast_art.and_then(|art| art.get("lead")) {
        definition.insert("portrait".into(), lead.clone());
    }
    if let (Some(supporting), Some(portrait)) = (
        definition
            .get_mut("supportingCharacter")
            .and_then(|v| v.as_object_mut()),
        cast_art
            .and_then(|art| art.get("supporting"))
            .or_else(|| media["supportingCharacter"].get("portrait")),
    ) {
        supporting.insert("portrait".into(), portrait.clone());
    }
    if let Some(ensemble) = definition
        .get_mut("ensemble")
        .and_then(|v| v.as_array_mut())
    {
        for (index, person) in ensemble.iter_mut().enumerate() {
            let source = &media["ensemble"][index];
            if source["name"] == person["name"] {
                if let Some(image) = source.get("portrait") {
                    person["portrait"] = image.clone();
                }
            }
        }
    }
    serde_json::from_value(origin).ok()
}

/// Match the local catalog before accepting an edition switch. A private
/// rehearsal may have the next edition number and the same gameplay seed.
/// An absent catalog entry is normal after a validated adventure import.
pub(crate) fn permits_edition_copy(
    prefs: &std::collections::BTreeMap<String, String>,
    story: &str,
) -> bool {
    let Some(raw) = prefs.get("locallore.creator.v1") else {
        return true;
    };
    let Ok(catalog) = serde_json::from_str::<serde_json::Value>(raw) else {
        return false;
    };
    catalog["titles"].as_array().is_some_and(|titles| {
        titles
            .iter()
            .all(|t| t["scope"]["story"] != story || t["rehearsalFor"].is_null())
    })
}

pub(crate) fn archive_title(
    prefs: &std::collections::BTreeMap<String, String>,
    seed: &locallore::contracts::Seed,
    story_title: &str,
) -> Option<String> {
    let catalog = prefs
        .get("locallore.creator.v1")
        .and_then(|raw| serde_json::from_str::<serde_json::Value>(raw).ok());
    let title = catalog
        .as_ref()
        .and_then(|c| c["titles"].as_array())
        .and_then(|titles| {
            titles.iter().find(|t| {
                t["scope"]["story"] == seed.scope.story
                    && t["scope"]["branch"] == seed.scope.branch
                    && t["title"] == story_title
            })
        });
    if let Some(title) = title {
        let art = prefs
            .get(&format!(
                "locallore.creator.cast-art.v1:{}",
                seed.scope.story
            ))
            .and_then(|raw| serde_json::from_str(raw).ok());
        let definition = definition_with_media(seed, story_title, title, art.as_ref())?;
        return String::from_utf8(encode(definition).ok()?).ok();
    }
    let file = prefs.get(&format!(
        "locallore.creator.archived-title.v1:{}",
        seed.scope.story
    ))?;
    validate_archived_title(file, seed, story_title).ok()?;
    Some(file.clone())
}

/// Only a local presentation can change. Verify against the source seed
/// again, not just the edition numbers or a renderer-provided comparison.
pub(crate) fn compatible_presentation(
    original: &str,
    revised: &str,
    seed: &locallore::contracts::Seed,
    story_title: &str,
) -> bool {
    let (Ok(previous), Ok(next)) = (decode(original.as_bytes()), decode(revised.as_bytes())) else {
        return false;
    };
    let (Some(a), Some(b)) = (
        &previous.definition.publication,
        &next.definition.publication,
    ) else {
        return false;
    };
    a.title_id == b.title_id
        && a.creator == b.creator
        && a.creator_id == b.creator_id
        && a.edition < b.edition
        && previous
            .definition
            .cast_directory
            .iter()
            .map(|p| (&p.name, &p.role))
            .eq(next
                .definition
                .cast_directory
                .iter()
                .map(|p| (&p.name, &p.role)))
        && validate_archived_title(original, seed, story_title).is_ok()
        && validate_archived_title(revised, seed, story_title).is_ok()
}

pub(crate) fn validate_archived_title(
    file: &str,
    seed: &locallore::contracts::Seed,
    story_title: &str,
) -> Result<(), String> {
    let provided = serde_json::to_value(decode(file.as_bytes())?.definition)
        .map_err(|_| "InvalidTitleFile")?;
    let expected = definition_with_media(seed, story_title, &provided, None)
        .ok_or("InvalidTitleDefinition")?;
    if serde_json::to_value(expected).map_err(|_| "InvalidTitleDefinition")? != provided {
        return Err("InvalidTitleDefinition".into());
    }
    Ok(())
}

fn title_extension(path: &Path) -> bool {
    path.extension()
        .and_then(|value| value.to_str())
        .is_some_and(|value| value.eq_ignore_ascii_case(EXTENSION))
}

pub(crate) fn read_file(path: &Path) -> Result<TitleImport, String> {
    if !title_extension(path) {
        return Err("InvalidTitleFile".into());
    }
    let pins = archive::pin(path).map_err(|_| "TitleReadFailed")?;
    #[cfg(windows)]
    let file = pins.last().ok_or("TitleReadFailed")?;
    #[cfg(not(windows))]
    let file = {
        let _ = pins;
        File::open(path).map_err(|_| "TitleReadFailed")?
    };
    let metadata = file.metadata().map_err(|_| "TitleReadFailed")?;
    if !metadata.is_file() {
        return Err("TitleReadFailed".into());
    }
    if metadata.len() > MAX_FILE_BYTES as u64 {
        return Err("TitleFileTooLarge".into());
    }
    let mut bytes = Vec::with_capacity(metadata.len() as usize);
    file.take(MAX_FILE_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "TitleReadFailed")?;
    decode(&bytes)
}

// Steam places downloaded items alongside its common directory. The standalone
// edition also works with manual files when no matching app manifest exists.
fn steam_workshop_cache() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let common = exe.parent()?.parent()?;
    let apps = common.parent()?;
    if !common.file_name()?.to_str()?.eq_ignore_ascii_case("common")
        || !apps
            .file_name()?
            .to_str()?
            .eq_ignore_ascii_case("steamapps")
        || !apps.join("appmanifest_5780070.acf").is_file()
    {
        return None;
    }
    Some(apps.join("workshop").join("content").join("5780070"))
}

pub(crate) fn workshop_item(root: &Path, id: &str) -> Result<TitleImport, String> {
    let number: u64 = id.parse().map_err(|_| "InvalidWorkshopItem")?;
    if number == 0 || number.to_string() != id {
        return Err("InvalidWorkshopItem".into());
    }
    read_file(&root.join(id).join("story.locallore-title")).map_err(|error| {
        if error == "TitleReadFailed" {
            "WorkshopDownloadUnavailable".into()
        } else {
            error
        }
    })
}

pub(crate) fn workshop_preview(
    root: &Path,
    id: &str,
    expected_key: Option<&str>,
) -> Result<TitleImport, String> {
    let expected_key = expected_key.ok_or("WorkshopEditionChanged")?;
    let current = workshop_item(root, id)?;
    if current.key != expected_key {
        return Err("WorkshopEditionChanged".into());
    }
    Ok(current)
}

pub(crate) fn cached_workshop_titles(
    root: Option<&Path>,
    after: u64,
) -> Result<serde_json::Value, String> {
    use serde_json::json;
    let empty = json!({"items":[],"more":false});
    let Some(root) = root else { return Ok(empty) };
    if !root.exists() {
        return Ok(empty);
    }
    let _pins = archive::pin(root)?;
    let mut ids = Vec::new();
    for entry in std::fs::read_dir(root).map_err(|_| "WorkshopReadFailed")? {
        let entry = entry.map_err(|_| "WorkshopReadFailed")?;
        let key = entry.file_name();
        let Some(name) = key.to_str() else { continue };
        let Ok(id) = name.parse::<u64>() else {
            continue;
        };
        if id > after && id.to_string() == name {
            ids.push(id);
        }
    }
    ids.sort_unstable();
    let more = ids.len() > 20;
    let items: Vec<_> = ids.into_iter().take(20).map(|id| {
        let id = id.to_string();
        match workshop_item(root, &id) {
            Ok(item) => json!({
                "id": id,
                "title": item.definition.title,
                "edition": item.key,
                "editionNumber": item.definition.publication.as_ref().map(|publication| publication.edition),
            }),
            Err(error) => json!({"id":id,"error":error})
        }
    }).collect();
    Ok(json!({"items":items,"more":more}))
}

#[tauri::command]
pub(crate) async fn portable_workshop_list(
    window: WebviewWindow,
    workspace: State<'_, WorkspaceState>,
    after: Option<String>,
) -> Result<serde_json::Value, String> {
    let epoch = workspace.lease.capture(window.label())?;
    let lease = workspace.lease.clone();
    let after = after
        .as_deref()
        .unwrap_or("0")
        .parse()
        .map_err(|_| "InvalidWorkshopItem")?;
    tauri::async_runtime::spawn_blocking(move || {
        let value = cached_workshop_titles(steam_workshop_cache().as_deref(), after)?;
        lease.dispatch(epoch, || Ok(value))
    })
    .await
    .map_err(|_| "WorkshopReadFailed".to_owned())?
}

pub(crate) fn write_file(
    target: &Path,
    bytes: &[u8],
    lease: &WindowLease,
    epoch: u64,
) -> Result<(), String> {
    if !title_extension(target) {
        return Err("InvalidTitleExtension".into());
    }
    write_checked_file(target, bytes, |handle, stage, target| {
        lease.dispatch(epoch, || exports::atomic_finalize(handle, stage, target))
    })
}

/// The backup caller already holds the player's lease throughout its SQLite transaction.
pub(crate) fn write_checked_file(
    target: &Path,
    bytes: &[u8],
    publish: impl FnOnce(&File, &Path, &Path) -> Result<(), String>,
) -> Result<(), String> {
    let parent = target.parent().ok_or("TitleWriteFailed")?;
    let _pins = archive::pin(parent).map_err(|_| "TitleWriteFailed")?;
    let stage = parent.join(format!(
        ".locallore-title-{}.partial",
        exports::identifier()?
    ));
    let mut options = OpenOptions::new();
    options.read(true).write(true).create_new(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options
            .share_mode(1)
            .access_mode(0x80000000 | 0x40000000 | 0x00010000);
    }
    let mut file = options.open(&stage).map_err(|_| "TitleWriteFailed")?;
    let result = (|| {
        file.write_all(bytes).map_err(|_| "TitleWriteFailed")?;
        file.sync_all().map_err(|_| "TitleWriteFailed")?;
        publish(&file, &stage, target)
    })();
    if result.is_err() {
        discard_stage(file, &stage)?;
    }
    result
}

#[cfg(windows)]
fn discard_stage(file: File, _: &Path) -> Result<(), String> {
    use std::{mem::size_of, os::windows::io::AsRawHandle};
    use windows::Win32::{
        Foundation::HANDLE,
        Storage::FileSystem::{
            FileDispositionInfo, SetFileInformationByHandle, FILE_DISPOSITION_INFO,
        },
    };
    let disposition = FILE_DISPOSITION_INFO { DeleteFile: true };
    unsafe {
        SetFileInformationByHandle(
            HANDLE(file.as_raw_handle()),
            FileDispositionInfo,
            (&disposition as *const FILE_DISPOSITION_INFO).cast(),
            size_of::<FILE_DISPOSITION_INFO>() as u32,
        )
    }
    .map_err(|_| "TitleCleanupFailed".into())
}

#[cfg(not(windows))]
fn discard_stage(file: File, stage: &Path) -> Result<(), String> {
    drop(file);
    std::fs::remove_file(stage).map_err(|_| "TitleCleanupFailed".into())
}

#[tauri::command]
pub(crate) async fn portable_title_edition_key(
    window: WebviewWindow,
    workspace: State<'_, WorkspaceState>,
    definition: Definition,
) -> Result<String, String> {
    let epoch = workspace.lease.capture(window.label())?;
    let lease = workspace.lease.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let key = checked_edition_key(definition)?;
        lease.dispatch(epoch, || Ok(key))
    })
    .await
    .map_err(|_| "Transport".to_owned())?
}

#[tauri::command]
pub(crate) async fn portable_title_select(
    window: WebviewWindow,
    workspace: State<'_, WorkspaceState>,
    workshop_item_id: Option<String>,
    workshop_edition_key: Option<String>,
) -> Result<Option<TitleImport>, String> {
    let epoch = workspace.lease.capture(window.label())?;
    let lease = workspace.lease.clone();
    let owner = owner_handle(&window)?;
    tauri::async_runtime::spawn_blocking(move || {
        let _picker = PICKER.try_lock().map_err(|_| "PickerUnavailable")?;
        if !lease.valid(epoch) {
            return Err("Closed".into());
        }
        let title = if let Some(id) = workshop_item_id {
            let root = steam_workshop_cache().ok_or("WorkshopUnavailable")?;
            Some(workshop_preview(
                &root,
                &id,
                workshop_edition_key.as_deref(),
            )?)
        } else {
            choose(owner, None)?.as_deref().map(read_file).transpose()?
        };
        lease.dispatch(epoch, || Ok(title))
    })
    .await
    .map_err(|_| "PickerUnavailable".to_owned())?
}

#[tauri::command]
pub(crate) async fn portable_title_export(
    window: WebviewWindow,
    workspace: State<'_, WorkspaceState>,
    definition: Definition,
) -> Result<bool, String> {
    let epoch = workspace.lease.capture(window.label())?;
    let lease = workspace.lease.clone();
    let owner = owner_handle(&window)?;
    tauri::async_runtime::spawn_blocking(move || {
        let filename = export_filename(&definition.title);
        let bytes = encode(definition)?;
        let _picker = PICKER.try_lock().map_err(|_| "PickerUnavailable")?;
        if !lease.valid(epoch) {
            return Err("Closed".into());
        }
        let Some(path) = choose(owner, Some(&filename))? else {
            return Ok(false);
        };
        if !lease.valid(epoch) {
            return Err("Closed".into());
        }
        write_file(&path, &bytes, &lease, epoch)?;
        Ok(true)
    })
    .await
    .map_err(|_| "PickerUnavailable".to_owned())?
}

#[cfg(windows)]
fn owner_handle(window: &WebviewWindow) -> Result<isize, String> {
    Ok(window.hwnd().map_err(|_| "Closed")?.0 as isize)
}

#[cfg(not(windows))]
fn owner_handle(_: &WebviewWindow) -> Result<isize, String> {
    Err("Unsupported".into())
}

fn export_filename(title: &str) -> String {
    let title = title.trim().trim_end_matches(['.', ' ']);
    let device = title
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_uppercase();
    let port = device
        .strip_prefix("COM")
        .or_else(|| device.strip_prefix("LPT"));
    let reserved = matches!(
        device.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) || port.is_some_and(|n| {
        matches!(
            n,
            "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
        )
    });
    let unusable = title.is_empty()
        || reserved
        || title
            .chars()
            .any(|c| c.is_control() || r#"<>:"/\|?*"#.contains(c));
    let stem = if unusable { "LocalLore Title" } else { title };
    format!("{stem}.{EXTENSION}")
}

#[cfg(windows)]
fn choose(owner: isize, filename: Option<&str>) -> Result<Option<PathBuf>, String> {
    use std::{ffi::OsString, os::windows::ffi::OsStringExt};
    use windows::{
        core::{w, Interface, HSTRING},
        Win32::{
            Foundation::{ERROR_CANCELLED, HWND},
            System::Com::*,
            UI::Shell::{Common::COMDLG_FILTERSPEC, *},
        },
    };
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED)
            .ok()
            .map_err(|_| "PickerUnavailable")?;
        let result = (|| {
            let dialog: IFileDialog = if filename.is_some() {
                let save: IFileSaveDialog =
                    CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER)
                        .map_err(|_| "PickerUnavailable")?;
                save.cast().map_err(|_| "PickerUnavailable")?
            } else {
                let open: IFileOpenDialog =
                    CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)
                        .map_err(|_| "PickerUnavailable")?;
                open.cast().map_err(|_| "PickerUnavailable")?
            };
            let mut options =
                FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST | FOS_NOCHANGEDIR | FOS_DONTADDTORECENT;
            if filename.is_none() {
                options |= FOS_FILEMUSTEXIST;
            }
            dialog
                .SetOptions(options)
                .map_err(|_| "PickerUnavailable")?;
            dialog
                .SetFileTypes(&[COMDLG_FILTERSPEC {
                    pszName: w!("LocalLore creator title (*.locallore-title)"),
                    pszSpec: w!("*.locallore-title"),
                }])
                .map_err(|_| "PickerUnavailable")?;
            dialog
                .SetDefaultExtension(w!("locallore-title"))
                .map_err(|_| "PickerUnavailable")?;
            if let Some(filename) = filename {
                dialog
                    .SetTitle(w!("Export a creator title"))
                    .map_err(|_| "PickerUnavailable")?;
                dialog
                    .SetFileName(&HSTRING::from(filename))
                    .map_err(|_| "PickerUnavailable")?;
            } else {
                dialog
                    .SetTitle(w!("Import a creator title"))
                    .map_err(|_| "PickerUnavailable")?;
            }
            if let Err(error) = dialog.Show(Some(HWND(owner as *mut _))) {
                return if error.code() == ERROR_CANCELLED.to_hresult() {
                    Ok(None)
                } else {
                    Err("PickerUnavailable".into())
                };
            }
            let item = dialog.GetResult().map_err(|_| "PickerUnavailable")?;
            let raw = item
                .GetDisplayName(SIGDN_FILESYSPATH)
                .map_err(|_| "PickerUnavailable")?;
            let path = OsString::from_wide(raw.as_wide());
            CoTaskMemFree(Some(raw.0.cast()));
            Ok(Some(PathBuf::from(path)))
        })();
        CoUninitialize();
        result
    }
}

#[cfg(not(windows))]
fn choose(_: isize, _: Option<&str>) -> Result<Option<PathBuf>, String> {
    Err("Unsupported".into())
}
