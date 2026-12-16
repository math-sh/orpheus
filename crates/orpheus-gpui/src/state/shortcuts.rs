//! Keyboard shortcuts matching `app/src/store/shortcuts.ts`.

use std::collections::BTreeMap;

use gpui::Keystroke;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    NewTask,
    Search,
    Jump,
    Board,
    Automations,
    TogglePanel,
}

impl Action {
    pub fn id(self) -> &'static str {
        match self {
            Action::NewTask => "new_task",
            Action::Search => "search",
            Action::Jump => "jump",
            Action::Board => "board",
            Action::Automations => "automations",
            Action::TogglePanel => "toggle_panel",
        }
    }
}

pub struct ActionDef {
    pub action: Action,
    pub label: &'static str,
    pub combo: &'static str,
}

pub const ACTIONS: [ActionDef; 6] = [
    ActionDef {
        action: Action::NewTask,
        label: "New task",
        combo: "Ctrl N",
    },
    ActionDef {
        action: Action::Search,
        label: "Search",
        combo: "Ctrl K",
    },
    ActionDef {
        action: Action::Jump,
        label: "Jump to the agent waiting the longest",
        combo: "Alt N",
    },
    ActionDef {
        action: Action::Board,
        label: "Board",
        combo: "Alt B",
    },
    ActionDef {
        action: Action::Automations,
        label: "Automations",
        combo: "Alt A",
    },
    ActionDef {
        action: Action::TogglePanel,
        label: "Show or hide the agent's sidebar",
        combo: "Ctrl Shift B",
    },
];

const RESERVED: [&str; 4] = ["Ctrl C", "Ctrl D", "Ctrl V", "Ctrl Enter"];

pub fn combo_of_keystroke(ks: &Keystroke) -> Option<String> {
    let raw = ks.key.as_str();
    if matches!(
        raw,
        "control" | "alt" | "shift" | "platform" | "super" | "meta" | ""
    ) {
        return None;
    }
    let key = match raw {
        "space" | " " => "Space".to_string(),
        "enter" => "Enter".to_string(),
        "escape" => "Escape".to_string(),
        "tab" => "Tab".to_string(),
        "backspace" => "Backspace".to_string(),
        "delete" => "Delete".to_string(),
        s if s.len() == 1 => s.to_uppercase(),
        s => {
            let mut chars = s.chars();
            let first = chars.next()?;
            format!("{}{}", first.to_uppercase(), chars.as_str())
        }
    };
    let is_fn = key.starts_with('F')
        && (2..=3).contains(&key.len())
        && key[1..].chars().all(|c| c.is_ascii_digit());
    let m = &ks.modifiers;
    if !is_fn && !m.control && !m.alt && !m.platform {
        return None;
    }
    let mut parts = Vec::new();
    if m.control {
        parts.push("Ctrl");
    }
    if m.alt {
        parts.push("Alt");
    }
    if m.shift {
        parts.push("Shift");
    }
    if m.platform {
        parts.push("Meta");
    }
    parts.push(&key);
    let combo = parts.join(" ");
    (!RESERVED.contains(&combo.as_str())).then_some(combo)
}

pub fn combo_for(action: Action, custom: &BTreeMap<String, String>) -> String {
    custom
        .get(action.id())
        .cloned()
        .unwrap_or_else(|| {
            ACTIONS
                .iter()
                .find(|a| a.action == action)
                .map_or("", |a| a.combo)
                .to_string()
        })
}

pub fn action_for(ks: &Keystroke, custom: &BTreeMap<String, String>) -> Option<Action> {
    let combo = combo_of_keystroke(ks)?;
    ACTIONS
        .iter()
        .find(|a| combo_for(a.action, custom) == combo)
        .map(|a| a.action)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::Modifiers;

    #[test]
    fn matches_default_and_skips_reserved() {
        let custom = BTreeMap::new();
        let ctrl_k = Keystroke {
            modifiers: Modifiers::control(),
            key: "k".into(),
            key_char: None,
        };
        assert_eq!(action_for(&ctrl_k, &custom), Some(Action::Search));

        let ctrl_c = Keystroke {
            modifiers: Modifiers::control(),
            key: "c".into(),
            key_char: None,
        };
        assert_eq!(combo_of_keystroke(&ctrl_c), None);
    }
}
