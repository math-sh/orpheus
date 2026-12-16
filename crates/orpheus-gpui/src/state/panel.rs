//! Right-side agent panel prefs matching `app/src/store/panel.ts`.

use std::path::Path;

use orpheus_core::agent::{Agent, AgentKind};
use serde::{Deserialize, Serialize};

use super::chat::AgentMode;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanelTab {
    Info,
    Diff,
    Pr,
}

impl PanelTab {
    pub fn label(self) -> &'static str {
        match self {
            PanelTab::Info => "Info",
            PanelTab::Diff => "Diff",
            PanelTab::Pr => "PR",
        }
    }
}

pub const MIN_PANEL: f32 = 300.0;
pub const MIN_TERMINAL: f32 = 320.0;
pub const DEFAULT_INFO_WIDTH: f32 = 380.0;
pub const DEFAULT_DIFF_WIDTH: f32 = 640.0;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct UiPrefs {
    pub info_width: f32,
    pub diff_width: f32,
    pub panel_open: bool,
    pub agent_mode: String,
}

impl Default for UiPrefs {
    fn default() -> Self {
        Self {
            info_width: DEFAULT_INFO_WIDTH,
            diff_width: DEFAULT_DIFF_WIDTH,
            panel_open: true,
            agent_mode: "terminal".into(),
        }
    }
}

impl UiPrefs {
    pub fn width_for(&self, tab: PanelTab) -> f32 {
        match tab {
            PanelTab::Diff => self.diff_width.max(MIN_PANEL),
            PanelTab::Info | PanelTab::Pr => self.info_width.max(MIN_PANEL),
        }
    }

    pub fn set_width(&mut self, tab: PanelTab, width: f32) {
        let clamped = width.max(MIN_PANEL);
        match tab {
            PanelTab::Diff => self.diff_width = clamped,
            PanelTab::Info | PanelTab::Pr => self.info_width = clamped,
        }
    }

    pub fn mode(&self) -> AgentMode {
        if self.agent_mode == "chat" {
            AgentMode::Chat
        } else {
            AgentMode::Terminal
        }
    }

    pub fn set_mode(&mut self, mode: AgentMode) {
        self.agent_mode = match mode {
            AgentMode::Chat => "chat".into(),
            AgentMode::Terminal => "terminal".into(),
        };
    }

    pub fn load(data_dir: &Path) -> Self {
        let path = data_dir.join("ui-prefs.json");
        std::fs::read_to_string(path)
            .ok()
            .and_then(|raw| serde_json::from_str::<UiPrefs>(&raw).ok())
            .map(|mut p| {
                if p.info_width < MIN_PANEL {
                    p.info_width = DEFAULT_INFO_WIDTH;
                }
                if p.diff_width < MIN_PANEL {
                    p.diff_width = DEFAULT_DIFF_WIDTH;
                }
                p
            })
            .unwrap_or_default()
    }

    pub fn save(&self, data_dir: &Path) {
        let path = data_dir.join("ui-prefs.json");
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, json);
        }
    }
}

pub fn tabs_of(agent: &Agent) -> Vec<PanelTab> {
    if agent.kind == AgentKind::Shell {
        vec![PanelTab::Info]
    } else if agent.worktree.is_some() {
        vec![PanelTab::Info, PanelTab::Diff, PanelTab::Pr]
    } else {
        vec![PanelTab::Info, PanelTab::Diff]
    }
}

pub fn resized_width(start_width: f32, start_x: f32, x: f32, room: f32) -> f32 {
    let max = (room - MIN_TERMINAL).max(MIN_PANEL);
    (start_width + start_x - x).clamp(MIN_PANEL, max).round()
}
