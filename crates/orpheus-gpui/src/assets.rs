//! Embedded SVG sprites and agent icons served via GPUI `AssetSource`.

use std::borrow::Cow;

use anyhow::Result;
use gpui::{AssetSource, SharedString};

pub struct Assets;

const FILES: &[(&str, &[u8])] = &[
    ("sprites/logo.svg", include_bytes!("../../../design/sprites/logo.svg")),
    ("sprites/logo-lit.svg", include_bytes!("../../../design/sprites/logo-lit.svg")),
    ("sprites/filo.svg", include_bytes!("../../../design/sprites/filo.svg")),
    ("sprites/filo-sleeping.svg", include_bytes!("../../../design/sprites/filo-sleeping.svg")),
    ("sprites/filo-party.svg", include_bytes!("../../../design/sprites/filo-party.svg")),
    ("sprites/filo-singing.svg", include_bytes!("../../../design/sprites/filo-singing.svg")),
    ("sprites/avatars/agent.svg", include_bytes!("../../../design/sprites/avatars/agent.svg")),
    ("sprites/avatars/antenna.svg", include_bytes!("../../../design/sprites/avatars/antenna.svg")),
    ("sprites/avatars/cactus.svg", include_bytes!("../../../design/sprites/avatars/cactus.svg")),
    ("sprites/avatars/cat.svg", include_bytes!("../../../design/sprites/avatars/cat.svg")),
    ("sprites/avatars/fox.svg", include_bytes!("../../../design/sprites/avatars/fox.svg")),
    ("sprites/avatars/frog.svg", include_bytes!("../../../design/sprites/avatars/frog.svg")),
    ("sprites/avatars/ghost.svg", include_bytes!("../../../design/sprites/avatars/ghost.svg")),
    ("sprites/avatars/glasses.svg", include_bytes!("../../../design/sprites/avatars/glasses.svg")),
    ("sprites/avatars/headphones.svg", include_bytes!("../../../design/sprites/avatars/headphones.svg")),
    ("sprites/avatars/moon.svg", include_bytes!("../../../design/sprites/avatars/moon.svg")),
    ("sprites/avatars/octopus.svg", include_bytes!("../../../design/sprites/avatars/octopus.svg")),
    ("sprites/avatars/owl.svg", include_bytes!("../../../design/sprites/avatars/owl.svg")),
    ("sprites/avatars/wizard.svg", include_bytes!("../../../design/sprites/avatars/wizard.svg")),
    ("agents/claude.svg", include_bytes!("../../../app/src/assets/agents/claude.svg")),
    ("agents/codex.svg", include_bytes!("../../../app/src/assets/agents/codex.svg")),
    ("agents/gemini.svg", include_bytes!("../../../app/src/assets/agents/gemini.svg")),
    ("agents/opencode.svg", include_bytes!("../../../app/src/assets/agents/opencode.svg")),
];

pub const AVATARS: &[&str] = &[
    "fox",
    "cat",
    "frog",
    "owl",
    "octopus",
    "ghost",
    "wizard",
    "cactus",
    "antenna",
    "glasses",
    "headphones",
    "moon",
];

pub fn avatar_path(avatar: Option<&str>) -> String {
    match avatar {
        Some(name) if AVATARS.contains(&name) => format!("sprites/avatars/{name}.svg"),
        _ => "sprites/avatars/agent.svg".to_string(),
    }
}

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        Ok(FILES
            .iter()
            .find(|(k, _)| *k == path)
            .map(|(_, bytes)| Cow::Borrowed(*bytes)))
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        Ok(FILES
            .iter()
            .filter(|(k, _)| k.starts_with(path))
            .map(|(k, _)| SharedString::from(*k))
            .collect())
    }
}
