//! Perguntas que um agente faz e que dá para responder sem abrir o terminal.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Acima disso o detalhe é cortado e a interface não oferece "Permitir".
const MAX_DETAIL: usize = 20_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuestionKind {
    Permission,
    Choice,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Question {
    /// Impede que uma resposta atinja um pedido diferente do que o usuário viu.
    pub id: String,
    pub kind: QuestionKind,
    pub text: String,
    /// O comando ou arquivo, inteiro.
    pub detail: String,
    pub options: Vec<String>,
    /// `false` quando o detalhe precisou ser cortado.
    pub complete: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Answer {
    pub question_id: String,
    #[serde(default)]
    pub allow: Option<bool>,
    #[serde(default)]
    pub choice: Option<usize>,
    /// Texto livre: motivo da recusa, ou uma resposta fora das opções.
    #[serde(default)]
    pub message: Option<String>,
}

/// Monta a pergunta a partir de um `PermissionRequest`. `None` quando só o
/// terminal sabe responder (várias perguntas de uma vez ou múltipla escolha).
pub fn from_request(id: String, tool: &str, input: &Value) -> Option<Question> {
    if tool == "AskUserQuestion" {
        let list = input["questions"].as_array()?;
        let [q] = list.as_slice() else { return None };
        if q["multiSelect"].as_bool() == Some(true) {
            return None;
        }
        let options: Vec<String> = q["options"]
            .as_array()?
            .iter()
            .filter_map(|o| o["label"].as_str().map(String::from))
            .collect();
        if options.is_empty() {
            return None;
        }
        return Some(Question {
            id,
            kind: QuestionKind::Choice,
            text: q["question"].as_str()?.to_string(),
            detail: String::new(),
            options,
            complete: true,
        });
    }
    // Aprovar um plano mostra um diálogo próprio, com mais de duas saídas.
    if tool == "ExitPlanMode" {
        return None;
    }
    let detail = match (tool, input["command"].as_str()) {
        ("Bash", Some(command)) => command.to_string(),
        _ => serde_json::to_string_pretty(input).unwrap_or_default(),
    };
    let complete = detail.chars().count() <= MAX_DETAIL;
    Some(Question {
        id,
        kind: QuestionKind::Permission,
        text: format!("Posso usar {tool}?"),
        detail: detail.chars().take(MAX_DETAIL).collect(),
        options: Vec::new(),
        complete,
    })
}

/// A decisão que o hook devolve ao Claude.
pub fn decision(question: &Question, input: &Value, answer: &Answer) -> Option<Value> {
    let decision = match question.kind {
        QuestionKind::Permission => match answer.allow? {
            true if question.complete => json!({ "behavior": "allow" }),
            true => return None,
            false => json!({
                "behavior": "deny",
                "message": answer.message.clone().unwrap_or_else(|| "O usuário negou.".into()),
            }),
        },
        QuestionKind::Choice => {
            let chosen = match (answer.choice, &answer.message) {
                (Some(i), _) => question.options.get(i)?.clone(),
                (None, Some(text)) => text.clone(),
                (None, None) => return None,
            };
            let mut updated = input.clone();
            updated["answers"] = json!({ question.text.clone(): chosen });
            json!({ "behavior": "allow", "updatedInput": updated })
        }
    };
    Some(json!({
        "hookSpecificOutput": { "hookEventName": "PermissionRequest", "decision": decision }
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(allow: Option<bool>, choice: Option<usize>) -> Answer {
        Answer {
            question_id: "q".into(),
            allow,
            choice,
            message: None,
        }
    }

    #[test]
    fn permission_shows_the_whole_command() {
        let input = json!({ "command": "rm -rf build && make", "description": "limpa" });
        let q = from_request("q".into(), "Bash", &input).unwrap();
        assert_eq!(q.detail, "rm -rf build && make");
        let out = decision(&q, &input, &answer(Some(true), None)).unwrap();
        assert_eq!(out["hookSpecificOutput"]["decision"]["behavior"], "allow");
    }

    #[test]
    fn a_cut_command_cannot_be_allowed() {
        let input = json!({ "command": "x".repeat(MAX_DETAIL + 1) });
        let q = from_request("q".into(), "Bash", &input).unwrap();
        assert!(!q.complete);
        assert!(decision(&q, &input, &answer(Some(true), None)).is_none());
        assert!(decision(&q, &input, &answer(Some(false), None)).is_some());
    }

    #[test]
    fn choice_fills_the_answers() {
        let input = json!({ "questions": [{ "question": "Cor?", "options": [{ "label": "azul" }, { "label": "verde" }] }] });
        let q = from_request("q".into(), "AskUserQuestion", &input).unwrap();
        let out = decision(&q, &input, &answer(None, Some(1))).unwrap();
        let updated = &out["hookSpecificOutput"]["decision"]["updatedInput"];
        assert_eq!(updated["answers"]["Cor?"], "verde");
        assert!(decision(&q, &input, &answer(None, Some(5))).is_none());
    }
}
