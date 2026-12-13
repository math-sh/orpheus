//! A CLI `orpheus`, usada pelos hooks e pelos bots de dentro de um agente.

use std::ffi::OsString;
use std::io::Read;
use std::path::PathBuf;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};
use orpheus_core::launch::PERMISSION_TIMEOUT_SECS;
use orpheus_core::messages::{MessageKind, SendRequest};
use serde_json::{Value, json};

#[derive(Parser)]
#[command(name = "orpheus", about = "Fala com o Orpheus de dentro de um agente")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Repassa um hook do agente (uso interno).
    Hook {
        source: String,
        /// O Codex manda o JSON como argumento; o Claude, pela entrada padrão.
        payload: Option<String>,
    },
    /// Envia uma mensagem a outro agente ou bot.
    Send {
        /// bot:<nome> ou agent:<id>
        #[arg(long, default_value = "")]
        to: String,
        /// question, reply, handoff ou note
        #[arg(long = "type", default_value = "note")]
        kind: MessageKind,
        #[arg(long, default_value = "")]
        subject: String,
        #[arg(long, conflicts_with = "body_file")]
        body: Option<String>,
        #[arg(long)]
        body_file: Option<PathBuf>,
        /// Em um handoff, cria um worktree com esta branch.
        #[arg(long)]
        worktree: Option<String>,
    },
    /// Lista os agentes.
    Ls {
        #[arg(long)]
        json: bool,
    },
}

pub fn run(args: Vec<OsString>) -> i32 {
    let cli = match Cli::try_parse_from(args) {
        Ok(cli) => cli,
        Err(e) => {
            let _ = e.print();
            return e.exit_code();
        }
    };
    match cli.command {
        // Um hook nunca pode atrapalhar o agente: sem saída e sempre sucesso.
        Command::Hook { source, payload } => {
            if let Err(e) = hook(&source, payload) {
                eprintln!("orpheus hook: {e:#}");
            }
            0
        }
        command => match execute(command) {
            Ok(()) => 0,
            Err(e) => {
                eprintln!("orpheus: {e:#}");
                1
            }
        },
    }
}

fn execute(command: Command) -> Result<()> {
    match command {
        Command::Send {
            to,
            kind,
            subject,
            body,
            body_file,
            worktree,
        } => {
            let body = match (body, body_file) {
                (Some(b), _) => b,
                (None, Some(f)) => {
                    std::fs::read_to_string(&f).with_context(|| format!("lendo {}", f.display()))?
                }
                (None, None) => bail!("informe --body ou --body-file"),
            };
            let request = SendRequest {
                to,
                kind,
                subject,
                body,
                worktree,
            };
            let sent = call("/send", Some(serde_json::to_value(request)?))?;
            println!(
                "enviado para {} (agent:{})",
                sent["to_name"].as_str().unwrap_or("?"),
                sent["to_agent"].as_str().unwrap_or("?")
            );
        }
        Command::Ls { json } => {
            let agents = call("/agents", None)?;
            if json {
                println!("{agents:#}");
                return Ok(());
            }
            for a in agents.as_array().into_iter().flatten() {
                let text = |k: &str| a[k].as_str().unwrap_or("-").to_string();
                println!(
                    "agent:{}  {:<10} {:<10} {}",
                    text("id"),
                    text("state"),
                    a["bot"]
                        .as_str()
                        .unwrap_or_else(|| a["kind"].as_str().unwrap_or("-")),
                    text("title")
                );
            }
        }
        Command::Hook { .. } => unreachable!("tratado em run"),
    }
    Ok(())
}

/// Os campos de um hook podem carregar arquivos inteiros; só o necessário segue.
fn trim_hook(source: &str, raw: &str) -> Result<Value> {
    let v: Value = serde_json::from_str(raw)?;
    let cut = |v: &Value| v.as_str().map(|s| s.chars().take(500).collect::<String>());
    Ok(if source == "codex" {
        json!({
            "hook_event_name": v["type"],
            "last_assistant_message": cut(&v["last-assistant-message"]),
        })
    } else {
        json!({
            "hook_event_name": v["hook_event_name"],
            "tool_name": v["tool_name"],
            "tool_input": if v["tool_input"].to_string().len() < 512 * 1024 { v["tool_input"].clone() } else { Value::Null },
            "notification_type": v["notification_type"],
            "session_id": v["session_id"],
            "message": cut(&v["message"]),
            "prompt": cut(&v["prompt"]),
            "last_assistant_message": cut(&v["last_assistant_message"]),
        })
    })
}

fn hook(source: &str, payload: Option<String>) -> Result<()> {
    // Fora do Orpheus (uma sessão comum do Codex, por exemplo) não há o que fazer.
    if std::env::var_os("ORPHEUS_HOOK_URL").is_none() {
        return Ok(());
    }
    let raw = match payload {
        Some(p) => p,
        None => {
            let mut s = String::new();
            std::io::stdin()
                .take(16 * 1024 * 1024)
                .read_to_string(&mut s)?;
            s
        }
    };
    let event = trim_hook(source, &raw)?;
    if event["hook_event_name"] == "PermissionRequest" {
        // A única saída que um hook daqui produz: a decisão do usuário.
        let wait = Duration::from_secs(PERMISSION_TIMEOUT_SECS - 10);
        let decision = call_within("/ask", Some(event), wait)?;
        if decision.get("hookSpecificOutput").is_some() {
            println!("{decision}");
        }
    } else {
        call("/hook", Some(event))?;
    }
    Ok(())
}

fn call(path: &str, body: Option<Value>) -> Result<Value> {
    call_within(path, body, Duration::from_secs(4))
}

fn call_within(path: &str, body: Option<Value>, wait: Duration) -> Result<Value> {
    let url = std::env::var("ORPHEUS_HOOK_URL")
        .context("este comando só funciona dentro de um agente do Orpheus")?;
    let auth = format!("Bearer {}", std::env::var("ORPHEUS_TOKEN")?);
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(wait))
        .http_status_as_error(false)
        .proxy(None)
        .build()
        .into();
    let full = format!("{url}{path}");
    let mut response = match body {
        Some(b) => agent
            .post(&full)
            .header("Authorization", &auth)
            .send(b.to_string())?,
        None => agent.get(&full).header("Authorization", &auth).call()?,
    };
    let ok = response.status().is_success();
    let value: Value = serde_json::from_str(&response.body_mut().read_to_string()?)?;
    if !ok {
        bail!(
            "{}",
            value["error"]
                .as_str()
                .unwrap_or("o Orpheus recusou o pedido")
        );
    }
    Ok(value)
}
