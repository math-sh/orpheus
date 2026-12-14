//! Claude's status line, run through the real CLI from inside an agent.

use std::os::unix::fs::PermissionsExt;
use std::time::{Duration, Instant};

use orpheus_core::launch::Programs;
use orpheus_core::{AgentKind, Config, CreateAgent, Hub};

#[test]
fn reports_the_plan_limits_and_still_draws_the_users_line() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let project = root.join("project");
    std::fs::create_dir_all(project.join(".claude")).unwrap();
    std::fs::write(
        project.join(".claude/settings.json"),
        r#"{"statusLine":{"type":"command","command":"printf 'mine: '; cat"}}"#,
    )
    .unwrap();

    // Stands in for Claude Code running the status line.
    let input = format!(
        r#"{{"workspace":{{"project_dir":"{}"}},"rate_limits":{{"five_hour":{{"used_percentage":82,"resets_at":2000}}}}}}"#,
        project.display()
    );
    let drawn = root.join("drawn");
    let fake = root.join("fake-claude");
    std::fs::write(
        &fake,
        format!(
            "#!/bin/sh\nprintf %s '{input}' | orpheus statusline > {}\nexec cat\n",
            drawn.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();

    let data_dir = root.join("data");
    let hub = Hub::start(Config {
        data_dir: data_dir.clone(),
        bots_dir: root.join("bots"),
        worktrees_dir: root.join("worktrees"),
        cli_command: vec![env!("CARGO_BIN_EXE_orpheus").into()],
        programs: Programs {
            claude: fake.to_string_lossy().into_owned(),
            codex: "true".into(),
            shell: "sh".into(),
            gh: "true".into(),
        },
    })
    .unwrap();
    let agent = hub
        .create_agent(CreateAgent {
            project: project.to_string_lossy().into_owned(),
            kind: Some(AgentKind::Claude),
            ..Default::default()
        })
        .unwrap();

    let expected = format!("mine: {input}");
    let deadline = Instant::now() + Duration::from_secs(10);
    while hub.usage().is_empty() || std::fs::read_to_string(&drawn).unwrap_or_default() != expected
    {
        assert!(Instant::now() < deadline, "timed out");
        std::thread::sleep(Duration::from_millis(20));
    }
    let usage = &hub.usage()[0];
    assert_eq!(usage.provider, AgentKind::Claude);
    assert_eq!(usage.windows[0].used_percent, 82.0);
    assert_eq!(usage.windows[0].resets_at, Some(2_000_000));
    assert!(data_dir.join("usage.json").is_file());
    hub.kill_agent(&agent.id);
}
