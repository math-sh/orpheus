//! Teste manual com o Claude Code real: o Orpheus responde uma pergunta e um
//! pedido de permissão. Uso: cargo run --example smoke_question -- <pasta vazia>

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use orpheus_core::launch::Programs;
use orpheus_core::question::Answer;
use orpheus_core::{AgentState, Config, CreateAgent, Hub};

fn main() -> anyhow::Result<()> {
    let home = PathBuf::from(std::env::args().nth(1).expect("informe uma pasta"));
    std::fs::create_dir_all(home.join("repo"))?;
    let home = home.canonicalize()?;
    let claude = home.join("claude-manual");
    std::fs::write(
        &claude,
        "#!/bin/sh\nexec claude --permission-mode default --model=claude-haiku-5-5 \"$@\"\n",
    )?;
    std::fs::set_permissions(&claude, std::fs::Permissions::from_mode(0o755))?;
    let cli = std::env::current_exe()?
        .parent()
        .unwrap()
        .join("../orpheus")
        .canonicalize()?;
    let hub = Hub::start(Config {
        data_dir: home.join("data"),
        bots_dir: home.join("bots"),
        worktrees_dir: home.join("worktrees"),
        cli_command: vec![cli.to_string_lossy().into_owned()],
        programs: Programs {
            claude: claude.to_string_lossy().into_owned(),
            ..Default::default()
        },
    })?;
    let agent = hub.create_agent(CreateAgent {
        project: home.join("repo").to_string_lossy().into_owned(),
        prompt: "Primeiro use AskUserQuestion para perguntar qual cor eu prefiro (azul ou verde). Depois execute o comando bash `echo COR > cor.txt` trocando COR pela resposta. Por fim responda apenas FEITO.".into(),
        ..Default::default()
    })?;
    let start = Instant::now();
    let mut last = None;
    while start.elapsed() < Duration::from_secs(90) {
        let a = hub.agent(&agent.id)?;
        if last != Some(a.state) {
            println!(
                "{:>3}s {:?} {}",
                start.elapsed().as_secs(),
                a.state,
                a.last_message
            );
            last = Some(a.state);
        }
        if let Some(q) = a.question {
            std::thread::sleep(Duration::from_secs(2));
            println!(
                "     pergunta {:?}: {} | {} | {:?}",
                q.kind, q.text, q.detail, q.options
            );
            let answer = Answer {
                question_id: q.id,
                allow: q.options.is_empty().then_some(true),
                choice: (!q.options.is_empty()).then_some(1),
                message: None,
            };
            println!("     respondido: {:?}", hub.answer(&agent.id, answer));
        }
        if a.state == AgentState::Done {
            break;
        }
        std::thread::sleep(Duration::from_millis(300));
    }
    println!(
        "cor.txt = {:?}",
        std::fs::read_to_string(home.join("repo/cor.txt"))
    );
    hub.shutdown();
    Ok(())
}
