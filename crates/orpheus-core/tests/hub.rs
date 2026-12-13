//! Hub de ponta a ponta com agentes falsos (um script no lugar do claude).

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use orpheus_core::bots::BotSpec;
use orpheus_core::launch::Programs;
use orpheus_core::merge::{Blocker, Method};
use orpheus_core::messages::{MessageKind, SendRequest};
use orpheus_core::question::Answer;
use orpheus_core::status::HookEvent;
use orpheus_core::{AgentState, Config, CreateAgent, Hub, worktree};

struct Fixture {
    dir: tempfile::TempDir,
    hub: Arc<Hub>,
    repo: PathBuf,
}

fn fixture() -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let repo = root.join("repo");
    std::fs::create_dir(&repo).unwrap();
    for args in [
        &["init", "-q", "-b", "main"][..],
        &["config", "user.email", "teste@example.com"],
        &["config", "user.name", "Teste"],
        &["config", "commit.gpgsign", "false"],
    ] {
        worktree::git(&repo, args).unwrap();
    }
    std::fs::write(repo.join("a.txt"), "um\n").unwrap();
    worktree::git(&repo, &["add", "."]).unwrap();
    worktree::git(&repo, &["commit", "-q", "-m", "init"]).unwrap();

    // O agente falso repete o que recebe.
    let fake = root.join("fake-claude");
    std::fs::write(&fake, "#!/bin/sh\nstty -echo\nexec cat\n").unwrap();
    std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();

    for name in ["dev", "reviewer"] {
        let bot = root.join("bots").join(name);
        std::fs::create_dir_all(&bot).unwrap();
        std::fs::write(bot.join("bot.json"), r#"{"agent":"claude"}"#).unwrap();
        std::fs::write(bot.join("SOUL.md"), format!("# {name}")).unwrap();
    }

    let hub = Hub::start(Config {
        data_dir: root.join("data"),
        bots_dir: root.join("bots"),
        worktrees_dir: root.join("worktrees"),
        cli_command: vec!["true".into()],
        programs: Programs {
            claude: fake.to_string_lossy().into_owned(),
            codex: "true".into(),
            shell: "sh".into(),
        },
    })
    .unwrap();
    Fixture { dir, hub, repo }
}

fn event(name: &str) -> HookEvent {
    HookEvent {
        hook_event_name: name.into(),
        ..Default::default()
    }
}

fn terminal(hub: &Hub, id: &str) -> Arc<Mutex<Vec<u8>>> {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let sink = seen.clone();
    hub.attach(
        id,
        Box::new(move |d| sink.lock().unwrap().extend_from_slice(d)),
    )
    .unwrap();
    seen
}

fn wait_for(what: &str, mut ready: impl FnMut() -> bool) {
    let start = Instant::now();
    while !ready() {
        assert!(start.elapsed() < Duration::from_secs(5), "esperando {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn contains(buf: &Mutex<Vec<u8>>, needle: &str) -> bool {
    String::from_utf8_lossy(&buf.lock().unwrap()).contains(needle)
}

fn new_dev(f: &Fixture, tree: bool) -> orpheus_core::Agent {
    f.hub
        .create_agent(CreateAgent {
            project: f.repo.to_string_lossy().into_owned(),
            bot: Some("dev".into()),
            prompt: "Corrigir o login".into(),
            worktree: tree,
            ..Default::default()
        })
        .unwrap()
}

#[test]
fn worktree_and_diff() {
    let f = fixture();
    let a = new_dev(&f, true);
    assert_eq!(a.branch.as_deref(), Some("corrigir-o-login"));
    let tree = Path::new(a.worktree.as_deref().unwrap());
    assert!(tree.starts_with(f.dir.path().canonicalize().unwrap().join("worktrees")));

    std::fs::write(tree.join("a.txt"), "dois\n").unwrap();
    std::fs::write(tree.join("novo.txt"), "x\ny\n").unwrap();
    let files = f.hub.diff_stats(&a.id).unwrap();
    assert_eq!(files.iter().map(|s| s.added).sum::<u32>(), 3);
    assert_eq!(files.iter().map(|s| s.removed).sum::<u32>(), 1);

    // Com mudanças não commitadas o worktree não é removido.
    assert!(f.hub.archive_agent(&a.id, true, false).is_err());
    assert!(tree.join("novo.txt").exists());

    // Um segundo agente com o mesmo título ganha outra branch.
    let b = new_dev(&f, true);
    assert_eq!(b.branch.as_deref(), Some("corrigir-o-login-2"));
    f.hub.shutdown();
}

#[test]
fn question_and_reply_between_bots() {
    let f = fixture();
    let dev = new_dev(&f, false);
    f.hub.handle_hook(&dev.id, &event("UserPromptSubmit"));

    let question = f
        .hub
        .send(
            &dev.id,
            SendRequest {
                to: "bot:reviewer".into(),
                kind: MessageKind::Question,
                subject: "Review round 1".into(),
                body: "/tmp/x".into(),
                worktree: None,
            },
        )
        .unwrap();
    let reviewer = f.hub.agent(&question.to_agent).unwrap();
    assert_eq!(reviewer.bot.as_deref(), Some("reviewer"));
    assert_eq!(reviewer.title, "Review round 1");
    assert_eq!(
        f.hub.agent(&dev.id).unwrap().waiting_on.as_deref(),
        Some("bot:reviewer")
    );

    let dev_screen = terminal(&f.hub, &dev.id);
    f.hub.handle_hook(&reviewer.id, &event("UserPromptSubmit"));
    let reply = SendRequest {
        kind: MessageKind::Reply,
        body: "APPROVED".into(),
        ..Default::default()
    };
    f.hub.send(&reviewer.id, reply).unwrap();

    // O dev ainda está trabalhando: a resposta espera o fim do turno.
    std::thread::sleep(Duration::from_millis(200));
    assert!(!contains(&dev_screen, "APPROVED"));
    f.hub.handle_hook(&dev.id, &event("Stop"));
    wait_for("a resposta no terminal do dev", || {
        contains(&dev_screen, "APPROVED")
    });
    let dev_now = f.hub.agent(&dev.id).unwrap();
    assert_eq!(dev_now.state, AgentState::Working);
    assert_eq!(dev_now.waiting_on, None);

    // A segunda rodada reaproveita a mesma sessão do reviewer.
    let again = f
        .hub
        .send(
            &dev.id,
            SendRequest {
                to: "bot:reviewer".into(),
                kind: MessageKind::Question,
                body: "rodada 2".into(),
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(again.to_agent, reviewer.id);
    assert_eq!(again.thread, question.thread);
    f.hub.shutdown();
}

#[test]
fn rejects_bad_requests() {
    let f = fixture();
    let dev = new_dev(&f, false);
    let send = |to: &str, kind, body: &str| {
        f.hub.send(
            &dev.id,
            SendRequest {
                to: to.into(),
                kind,
                body: body.into(),
                ..Default::default()
            },
        )
    };
    assert!(send("bot:../x", MessageKind::Question, "oi").is_err());
    assert!(send("bot:reviewer", MessageKind::Reply, "oi").is_err());
    assert!(send("bot:reviewer", MessageKind::Question, "  ").is_err());
    assert!(send("alguem", MessageKind::Note, "oi").is_err());
    f.hub.shutdown();
}

#[test]
fn hook_server_requires_the_token() {
    let f = fixture();
    let _ = new_dev(&f, false);
    let addr = f.hub.url().trim_start_matches("http://").to_string();
    let mut stream = std::net::TcpStream::connect(addr).unwrap();
    use std::io::{Read, Write};
    stream
        .write_all(b"GET /agents HTTP/1.1\r\nHost: x\r\nConnection: close\r\nAuthorization: Bearer errado\r\n\r\n")
        .unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    assert!(response.starts_with("HTTP/1.1 401"), "{response}");
    f.hub.shutdown();
}

fn request(tool: &str, input: serde_json::Value) -> HookEvent {
    HookEvent {
        tool_name: Some(tool.into()),
        tool_input: input,
        ..event("PermissionRequest")
    }
}

#[test]
fn permission_is_answered_through_the_hook() {
    let f = fixture();
    let a = new_dev(&f, false);
    let hub = f.hub.clone();
    let id = a.id.clone();
    let hook = std::thread::spawn(move || {
        hub.ask(
            &id,
            &request("Bash", serde_json::json!({ "command": "make deploy" })),
        )
    });
    wait_for("a pergunta", || {
        f.hub.agent(&a.id).unwrap().question.is_some()
    });
    let now = f.hub.agent(&a.id).unwrap();
    assert_eq!(now.state, AgentState::NeedsYou);
    let q = now.question.unwrap();
    assert_eq!(q.detail, "make deploy");

    let answer = |id: &str| Answer {
        question_id: id.into(),
        allow: Some(true),
        ..Default::default()
    };
    assert!(f.hub.answer(&a.id, answer("outra")).is_err());
    f.hub.answer(&a.id, answer(&q.id)).unwrap();
    let decision = hook.join().unwrap().unwrap();
    assert_eq!(
        decision["hookSpecificOutput"]["decision"]["behavior"],
        "allow"
    );
    assert_eq!(f.hub.agent(&a.id).unwrap().state, AgentState::Working);
    f.hub.shutdown();
}

#[test]
fn answering_in_the_terminal_releases_the_hook() {
    let f = fixture();
    let a = new_dev(&f, false);
    let hub = f.hub.clone();
    let id = a.id.clone();
    let hook = std::thread::spawn(move || {
        hub.ask(
            &id,
            &request("Bash", serde_json::json!({ "command": "ls" })),
        )
    });
    wait_for("a pergunta", || {
        f.hub.agent(&a.id).unwrap().question.is_some()
    });
    f.hub.input(&a.id, "1").unwrap();
    assert!(hook.join().unwrap().is_none());
    assert!(f.hub.agent(&a.id).unwrap().question.is_none());
    f.hub.shutdown();
}

fn commit(dir: &Path, file: &str, content: &str) {
    std::fs::write(dir.join(file), content).unwrap();
    worktree::git(dir, &["add", "."]).unwrap();
    worktree::git(dir, &["commit", "-q", "-m", file]).unwrap();
}

#[test]
fn local_merge_needs_a_clean_tree_and_aborts_on_conflict() {
    let f = fixture();
    let a = new_dev(&f, true);
    let tree = PathBuf::from(a.worktree.clone().unwrap());
    assert_eq!(
        f.hub.merge_plan(&a.id).unwrap().blocker,
        Some(Blocker::Empty)
    );
    std::fs::write(tree.join("b.txt"), "novo\n").unwrap();
    assert_eq!(
        f.hub.merge_plan(&a.id).unwrap().blocker,
        Some(Blocker::Dirty)
    );

    commit(&tree, "a.txt", "do agente\n");
    commit(&f.repo, "a.txt", "da base\n");
    let plan = f.hub.merge_plan(&a.id).unwrap();
    assert_eq!(plan.blocker, None);
    let err = f
        .hub
        .merge(&a.id, None, &plan.head, Method::Merge)
        .unwrap_err();
    assert!(err.to_string().contains("conflito"), "{err}");
    assert_eq!(
        std::fs::read_to_string(f.repo.join("a.txt")).unwrap(),
        "da base\n"
    );
    assert!(worktree::git(&f.repo, &["rev-parse", "-q", "--verify", "MERGE_HEAD"]).is_err());
    f.hub.shutdown();
}

#[test]
fn local_merge_brings_the_branch_in() {
    let f = fixture();
    let a = new_dev(&f, true);
    commit(Path::new(a.worktree.as_deref().unwrap()), "c.txt", "c\n");
    let plan = f.hub.merge_plan(&a.id).unwrap();
    assert!(
        f.hub
            .merge(&a.id, None, "outro-commit", Method::Merge)
            .is_err()
    );
    f.hub
        .merge(&a.id, plan.pr, &plan.head, Method::Merge)
        .unwrap();
    assert!(f.repo.join("c.txt").exists());
    f.hub.shutdown();
}

#[test]
fn bots_are_created_edited_and_moved_to_trash() {
    let f = fixture();
    let spec = |name: &str| BotSpec {
        name: name.into(),
        role: "revisa textos".into(),
        agent: orpheus_core::AgentKind::Claude,
        model: Some("  ".into()),
        effort: None,
        avatar: Some("coruja".into()),
    };
    assert!(f.hub.save_bot(&spec("../fora"), true).is_err());
    f.hub.save_bot(&spec("lia"), true).unwrap();
    assert!(f.hub.save_bot(&spec("lia"), true).is_err());
    f.hub.save_bot_doc("lia", "SOUL.md", "# lia\nnova").unwrap();
    assert!(f.hub.save_bot_doc("lia", "bot.json", "{}").is_err());
    f.hub.save_bot(&spec("lia"), false).unwrap();
    let lia = f.hub.bots().into_iter().find(|b| b.name == "lia").unwrap();
    assert_eq!(
        (lia.role.as_str(), lia.soul.as_str(), lia.model),
        ("revisa textos", "# lia\nnova", None)
    );
    f.hub.remove_bot("lia").unwrap();
    assert!(f.hub.bots().iter().all(|b| b.name != "lia"));
    assert!(
        f.dir
            .path()
            .join("bots-excluidos")
            .read_dir()
            .unwrap()
            .next()
            .is_some()
    );
    f.hub.shutdown();
}
