use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentKind {
    Claude,
    Codex,
    Shell,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentState {
    Starting,
    NeedsYou,
    Working,
    Done,
    Idle,
    Exited,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Agent {
    pub id: String,
    pub kind: AgentKind,
    pub bot: Option<String>,
    /// Raiz do projeto ao qual o agente pertence.
    pub project: String,
    /// Diretório em que o processo roda (o worktree, quando houver).
    pub cwd: String,
    pub branch: Option<String>,
    pub worktree: Option<String>,
    /// Commit a partir do qual o diff é calculado.
    pub base: Option<String>,
    pub state: AgentState,
    pub title: String,
    pub last_message: String,
    pub state_since: u64,
    pub session_id: Option<String>,
    pub subagents: u32,
    pub added: u32,
    pub removed: u32,
    pub waiting_on: Option<String>,
    pub exit_code: Option<u32>,
    #[serde(default)]
    pub created_at: u64,
    /// Branch de onde o worktree saiu; é nela que o merge local entra.
    #[serde(default)]
    pub base_branch: Option<String>,
    #[serde(default)]
    pub question: Option<crate::question::Question>,
}
