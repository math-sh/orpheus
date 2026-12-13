//! Mensagens entre agentes e o texto entregue no terminal do destinatário.

use std::str::FromStr;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MessageKind {
    Question,
    Reply,
    /// Passa o trabalho adiante: sempre abre uma sessão nova no destinatário.
    Handoff,
    #[default]
    Note,
}

impl MessageKind {
    pub fn as_str(self) -> &'static str {
        match self {
            MessageKind::Question => "question",
            MessageKind::Reply => "reply",
            MessageKind::Handoff => "handoff",
            MessageKind::Note => "note",
        }
    }
}

impl FromStr for MessageKind {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        match s {
            "question" => Ok(Self::Question),
            "reply" => Ok(Self::Reply),
            "handoff" => Ok(Self::Handoff),
            "note" => Ok(Self::Note),
            other => Err(format!("tipo de mensagem desconhecido: {other}")),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Message {
    pub id: i64,
    pub thread: String,
    pub from_agent: String,
    pub from_name: String,
    pub to_agent: String,
    pub to_name: String,
    pub kind: MessageKind,
    pub subject: String,
    pub body: String,
    pub created_at: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SendRequest {
    /// `bot:<nome>` ou `agent:<id>`. Vazio numa resposta: quem perguntou por último.
    #[serde(default)]
    pub to: String,
    #[serde(default)]
    pub kind: MessageKind,
    #[serde(default)]
    pub subject: String,
    pub body: String,
    /// Em um handoff, cria um worktree com esta branch para o destinatário.
    #[serde(default)]
    pub worktree: Option<String>,
}

impl Message {
    pub fn delivery_text(&self) -> String {
        let mut text = format!(
            "[Orpheus] {} de {}{}\n\n{}",
            self.kind.as_str(),
            self.from_name,
            if self.subject.is_empty() {
                String::new()
            } else {
                format!(" — {}", self.subject)
            },
            self.body
        );
        if self.kind == MessageKind::Question {
            text.push_str(&format!(
                "\n\nResponda com: orpheus send --type reply --to agent:{} --body \"...\"",
                self.from_agent
            ));
        }
        sanitize(&text)
    }
}

/// Tira caracteres de controle: o texto é colado no terminal de outro agente e um
/// ESC nele poderia sair da colagem e digitar comandos.
pub fn sanitize(text: &str) -> String {
    text.chars()
        .filter(|&c| c == '\n' || c == '\t' || !c.is_control())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_control_characters() {
        assert_eq!(sanitize("a\x1b[201~b\r\nc\x03"), "a[201~b\nc");
    }
}
