//! How much of each provider's plan limits is used, and when they reset.

use std::collections::HashMap;
use std::path::Path;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::agent::AgentKind;

const FILE: &str = "usage.json";

/// The order the windows are shown in; others go last.
const ORDER: [&str; 3] = ["5-hour", "Weekly", "Spend limit"];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Window {
    pub label: String,
    pub used_percent: f64,
    /// Milliseconds since 1970, when the provider says it.
    pub resets_at: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Usage {
    pub provider: AgentKind,
    pub windows: Vec<Window>,
    /// When the provider reported it, in milliseconds since 1970.
    pub updated_at: u64,
}

fn window(label: String, value: &Value, used: &str) -> Option<Window> {
    Some(Window {
        label,
        used_percent: value[used].as_f64()?,
        // Both providers count in seconds.
        resets_at: value["resets_at"].as_u64().map(|s| s.saturating_mul(1000)),
    })
}

/// The windows in the `rate_limits` of the JSON Claude Code gives a status line.
pub fn claude_windows(rate_limits: &Value) -> Vec<Window> {
    let keys = ["five_hour", "seven_day", "spend_limit"];
    keys.iter()
        .zip(ORDER)
        .filter_map(|(key, label)| window(label.into(), &rate_limits[key], "used_percentage"))
        .collect()
}

/// `300` is the 5-hour window, `10080` the weekly one.
fn label(minutes: u64) -> String {
    // Some versions report a minute short of the hour.
    let minutes = if minutes < 60 {
        minutes
    } else {
        minutes.div_ceil(60) * 60
    };
    match minutes {
        10_080 => "Weekly".into(),
        m if m >= 1440 && m % 1440 == 0 => format!("{}-day", m / 1440),
        m if m >= 60 => format!("{}-hour", m / 60),
        m => format!("{m}-minute"),
    }
}

/// The limits a line of a Codex rollout carries, if it is a `token_count`.
pub fn codex(line: &Value) -> Option<Usage> {
    let payload = &line["payload"];
    let limits = &payload["rate_limits"];
    // Some models have limits of their own, apart from the plan's.
    let plan = limits["limit_id"].as_str().is_none_or(|id| id == "codex");
    if payload["type"] != "token_count" || !plan {
        return None;
    }
    let windows: Vec<Window> = [("primary", "Primary"), ("secondary", "Secondary")]
        .iter()
        .filter_map(|(key, fallback)| {
            let value = &limits[key];
            let name = value["window_minutes"]
                .as_u64()
                .map_or_else(|| fallback.to_string(), label);
            window(name, value, "used_percent")
        })
        .collect();
    let at = chrono::DateTime::parse_from_rfc3339(line["timestamp"].as_str()?).ok()?;
    (!windows.is_empty()).then(|| Usage {
        provider: AgentKind::Codex,
        windows,
        updated_at: u64::try_from(at.timestamp_millis()).unwrap_or(0),
    })
}

/// The latest reading of each provider.
#[derive(Debug, Default)]
pub struct Limits {
    all: Vec<Usage>,
    /// What each Claude agent reported last.
    reported: HashMap<String, Vec<Window>>,
}

impl Limits {
    /// A missing or unreadable file means nothing is known yet.
    pub fn load(data_dir: &Path) -> Limits {
        let all = std::fs::read_to_string(data_dir.join(FILE))
            .ok()
            .and_then(|json| serde_json::from_str(&json).ok())
            .unwrap_or_default();
        Limits {
            all,
            ..Limits::default()
        }
    }

    pub fn save(&self, data_dir: &Path) -> Result<()> {
        std::fs::write(data_dir.join(FILE), serde_json::to_vec_pretty(&self.all)?)
            .context("saving the plan limits")
    }

    pub fn all(&self) -> Vec<Usage> {
        self.all.clone()
    }

    /// A dated reading, which replaces an older one. Says whether it did.
    pub fn read(&mut self, usage: Usage) -> bool {
        match self.all.iter_mut().find(|u| u.provider == usage.provider) {
            Some(old) if old.updated_at >= usage.updated_at => false,
            Some(old) => {
                *old = usage;
                true
            }
            None => {
                self.all.push(usage);
                true
            }
        }
    }

    /// What an agent's status line shows. It runs again without a new answer,
    /// repeating old numbers, so only what changed for that agent counts.
    pub fn report(&mut self, agent: &str, windows: Vec<Window>, now: u64) -> bool {
        let last = self.reported.entry(agent.to_string()).or_default();
        let news: Vec<Window> = windows
            .iter()
            .filter(|w| !last.contains(w))
            .cloned()
            .collect();
        *last = windows;
        if news.is_empty() {
            return false;
        }
        let at = self
            .all
            .iter()
            .position(|u| u.provider == AgentKind::Claude);
        let at = at.unwrap_or_else(|| {
            self.all.push(Usage {
                provider: AgentKind::Claude,
                windows: Vec::new(),
                updated_at: now,
            });
            self.all.len() - 1
        });
        let usage = &mut self.all[at];
        usage.updated_at = now;
        for window in news {
            match usage.windows.iter_mut().find(|w| w.label == window.label) {
                Some(old) => *old = window,
                None => usage.windows.push(window),
            }
        }
        usage.windows.sort_by_key(|w| {
            ORDER
                .iter()
                .position(|label| *label == w.label)
                .unwrap_or(ORDER.len())
        });
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn win(label: &str, used: f64) -> Window {
        Window {
            label: label.into(),
            used_percent: used,
            resets_at: Some(1000),
        }
    }

    #[test]
    fn reads_the_windows_claude_gives_a_status_line() {
        let limits = json!({
            "five_hour": {"used_percentage": 23.5, "resets_at": 1_738_425_600},
            "seven_day": {"used_percentage": 41},
        });
        assert_eq!(
            claude_windows(&limits),
            [
                Window {
                    label: "5-hour".into(),
                    used_percent: 23.5,
                    resets_at: Some(1_738_425_600_000),
                },
                Window {
                    label: "Weekly".into(),
                    used_percent: 41.0,
                    resets_at: None,
                },
            ]
        );
        assert!(claude_windows(&Value::Null).is_empty());
    }

    #[test]
    fn reads_codex_limits_from_a_token_count() {
        let line = |limit_id: Value, secondary: Value| {
            json!({"timestamp": "2026-12-14T11:00:00.500Z", "type": "event_msg", "payload": {
                "type": "token_count", "info": null, "rate_limits": {
                    "limit_id": limit_id,
                    "primary": {"used_percent": 12.0, "window_minutes": 299, "resets_at": 2000},
                    "secondary": secondary}}})
        };
        let week = json!({"used_percent": 80, "window_minutes": 10080, "resets_at": 3000});
        let usage = codex(&line(Value::Null, week)).unwrap();
        assert_eq!(usage.updated_at, 1_797_246_000_500);
        assert_eq!(
            usage.windows,
            [
                Window {
                    label: "5-hour".into(),
                    used_percent: 12.0,
                    resets_at: Some(2_000_000),
                },
                Window {
                    label: "Weekly".into(),
                    used_percent: 80.0,
                    resets_at: Some(3_000_000),
                },
            ]
        );
        assert_eq!(
            codex(&line(json!("codex"), Value::Null))
                .unwrap()
                .windows
                .len(),
            1
        );
        assert!(codex(&line(json!("codex_other"), Value::Null)).is_none());
        assert!(codex(&json!({"payload": {"type": "token_count"}})).is_none());
    }

    #[test]
    fn repeated_reports_do_not_bring_old_numbers_back() {
        let mut limits = Limits::default();
        assert!(limits.report("a", vec![win("Weekly", 10.0)], 1));
        assert!(limits.report("b", vec![win("5-hour", 50.0), win("Weekly", 20.0)], 2));
        // The status line of `a` runs again, with nothing new.
        assert!(!limits.report("a", vec![win("Weekly", 10.0)], 3));
        let usage = &limits.all()[0];
        assert_eq!(usage.windows, [win("5-hour", 50.0), win("Weekly", 20.0)]);
        assert_eq!(usage.updated_at, 2);
        // A window left out is kept.
        assert!(limits.report("b", vec![win("Weekly", 21.0)], 4));
        assert_eq!(limits.all()[0].windows[0], win("5-hour", 50.0));
    }

    #[test]
    fn keeps_the_newest_reading_on_disk() {
        let dir = tempfile::tempdir().unwrap();
        let usage = |used, at| Usage {
            provider: AgentKind::Codex,
            windows: vec![win("Weekly", used)],
            updated_at: at,
        };
        let mut limits = Limits::load(dir.path());
        assert!(limits.read(usage(5.0, 20)));
        assert!(!limits.read(usage(1.0, 10)));
        limits.save(dir.path()).unwrap();
        assert_eq!(Limits::load(dir.path()).all(), [usage(5.0, 20)]);
    }
}
