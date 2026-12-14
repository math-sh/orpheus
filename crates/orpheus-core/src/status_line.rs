//! The user's own Claude status line, which the one Orpheus sets stands in front of.

use std::path::Path;

use serde_json::Value;

/// The `statusLine` Claude Code would use for this project without Orpheus.
pub fn of_user(claude_home: &Path, project: &Path) -> Option<Value> {
    let files = [
        project.join(".claude/settings.local.json"),
        project.join(".claude/settings.json"),
        claude_home.join("settings.json"),
    ];
    files.iter().find_map(|file| {
        let json = std::fs::read_to_string(file).ok()?;
        let settings: Value = serde_json::from_str(&json).ok()?;
        let line = &settings["statusLine"];
        line["command"].is_string().then(|| line.clone())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_project_wins_over_the_user() {
        let dir = tempfile::tempdir().unwrap();
        let (home, project) = (dir.path().join("home"), dir.path().join("repo"));
        std::fs::create_dir_all(project.join(".claude")).unwrap();
        std::fs::create_dir_all(&home).unwrap();
        let set = |file: std::path::PathBuf, command: &str| {
            let json = format!(r#"{{"statusLine":{{"type":"command","command":"{command}"}}}}"#);
            std::fs::write(file, json).unwrap();
        };
        let command = || of_user(&home, &project).map(|l| l["command"].clone());
        assert_eq!(command(), None);
        set(home.join("settings.json"), "mine");
        assert_eq!(command(), Some("mine".into()));
        set(project.join(".claude/settings.json"), "shared");
        assert_eq!(command(), Some("shared".into()));
        set(project.join(".claude/settings.local.json"), "local");
        assert_eq!(command(), Some("local".into()));
    }
}
