//! Monta a linha de comando de cada tipo de agente.

use std::path::Path;

use anyhow::{Context, Result};
use serde_json::{Value, json};

use crate::agent::AgentKind;

pub struct Launch<'a> {
    pub kind: AgentKind,
    pub prompt: &'a str,
    pub system_prompt: Option<&'a str>,
    pub model: Option<&'a str>,
    pub effort: Option<&'a str>,
    /// Script que os hooks e os bots usam para falar com o Orpheus.
    pub cli: &'a Path,
    pub data_dir: &'a Path,
}

pub struct Programs {
    pub claude: String,
    pub codex: String,
    pub shell: String,
}

impl Default for Programs {
    fn default() -> Self {
        Programs {
            claude: "claude".into(),
            codex: "codex".into(),
            shell: std::env::var("SHELL").unwrap_or_else(|_| "bash".into()),
        }
    }
}

const HOOK_EVENTS: [&str; 10] = [
    "SessionStart",
    "UserPromptSubmit",
    "PreToolUse",
    "PostToolUse",
    "PostToolUseFailure",
    "PermissionRequest",
    "Notification",
    "Stop",
    "SubagentStart",
    "SubagentStop",
];

pub const PERMISSION_TIMEOUT_SECS: u64 = 600;

const MESSAGING_GUIDE: &str = "\
# Mensagens no Orpheus
- Perguntar a outro bot: `orpheus send --to bot:<nome> --type question --subject \"...\" --body \"...\"` e encerre o turno; a resposta te acorda.
- Responder: use o comando que veio no fim da pergunta.
- Passar o trabalho adiante: `orpheus send --to bot:<nome> --type handoff --worktree <branch> --subject \"...\" --body-file <arquivo>`.
- Ver quem está rodando: `orpheus ls`.";

fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', r"'\''"))
}

/// Configuração passada por `--settings`: os arquivos do usuário não são tocados.
pub fn claude_settings(cli: &Path, allow_messaging: bool) -> Value {
    let command = format!("{} hook claude", shell_quote(&cli.to_string_lossy()));
    let hooks: serde_json::Map<String, Value> = HOOK_EVENTS
        .iter()
        .map(|event| {
            // O pedido de permissão fica esperando o usuário responder pelo Orpheus.
            let timeout = if *event == "PermissionRequest" { PERMISSION_TIMEOUT_SECS } else { 5 };
            let entry = json!([{ "hooks": [{ "type": "command", "command": command, "timeout": timeout }] }]);
            (event.to_string(), entry)
        })
        .collect();
    let mut settings = json!({ "hooks": hooks });
    if allow_messaging {
        // Sem isso cada mensagem entre bots pararia num pedido de permissão.
        settings["permissions"] =
            json!({ "allow": ["Bash(orpheus send:*)", "Bash(orpheus ls:*)"] });
    }
    settings
}

pub fn command(programs: &Programs, l: Launch<'_>) -> Result<(String, Vec<String>)> {
    let mut args = Vec::new();
    let system = l.system_prompt.map(|s| format!("{s}\n\n{MESSAGING_GUIDE}"));
    match l.kind {
        AgentKind::Shell => Ok((programs.shell.clone(), args)),
        AgentKind::Claude => {
            let bot = system.is_some();
            let name = if bot {
                "claude-bot-settings.json"
            } else {
                "claude-settings.json"
            };
            let path = l.data_dir.join(name);
            std::fs::write(
                &path,
                serde_json::to_vec_pretty(&claude_settings(l.cli, bot))?,
            )
            .context("gravando as configurações do Claude")?;
            args.push("--settings".into());
            args.push(path.to_string_lossy().into_owned());
            // `=` impede que um valor começando com `-` vire outra opção.
            args.extend(l.model.map(|m| format!("--model={m}")));
            args.extend(l.effort.map(|e| format!("--effort={e}")));
            if let Some(s) = system {
                args.push("--append-system-prompt".into());
                args.push(s);
            }
            if !l.prompt.is_empty() {
                args.push("--".into());
                args.push(l.prompt.into());
            }
            Ok((programs.claude.clone(), args))
        }
        AgentKind::Codex => {
            // Strings JSON são strings TOML válidas.
            let notify = json!([l.cli.to_string_lossy(), "hook", "codex"]);
            args.push("-c".into());
            args.push(format!("notify={notify}"));
            args.extend(l.model.map(|m| format!("--model={m}")));
            if let Some(e) = l.effort {
                args.push("-c".into());
                args.push(format!("model_reasoning_effort={}", json!(e)));
            }
            if let Some(s) = system {
                args.push("-c".into());
                args.push(format!("developer_instructions={}", json!(s)));
            }
            if !l.prompt.is_empty() {
                args.push("--".into());
                args.push(l.prompt.into());
            }
            Ok((programs.codex.clone(), args))
        }
    }
}
