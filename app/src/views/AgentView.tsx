import { ArrowLeft, Pause } from "lucide-react";
import { useEffect, useState } from "react";
import { useShallow } from "zustand/react/shallow";
import { DiffView } from "../components/DiffView";
import { MergeDialog } from "../components/MergeDialog";
import { AgentQuestion } from "../components/QuestionActions";
import { Avatar } from "../components/Sprite";
import { Terminal } from "../components/Terminal";
import { CloseButton, Dialog, Thread } from "../components/ui";
import { type Agent, api } from "../lib/ipc";
import { useApp } from "../store/app";
import { baseName, columnOf, elapsed, STATE_NAMES } from "../store/board";

const CHIP = {
  turn: { background: "var(--turn-soft)", color: "var(--turn)" },
  done: { background: "var(--done-soft)", color: "var(--done)" },
  working: { background: "var(--s3)", color: "var(--text)" },
  idle: { background: "var(--s3)", color: "var(--muted)" },
};

export function AgentView({ id, initialTab }: { id: string; initialTab?: "term" | "diff" }) {
  const agent = useApp((s) => s.agents[id]);
  const messages = useApp(useShallow((s) => s.messages.filter((m) => m.from_agent === id || m.to_agent === id)));
  const { open, fail, toast } = useApp.getState();
  const [tab, setTab] = useState(initialTab ?? "term");
  const [reply, setReply] = useState("");
  const [merging, setMerging] = useState(false);
  const [now, setNow] = useState(Date.now());
  useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), 5000);
    return () => clearInterval(timer);
  }, []);
  useEffect(() => {
    if (initialTab) setTab(initialTab);
  }, [initialTab]);

  if (!agent) return <main className="shell"><p className="meta" style={{ padding: 20 }}>agente arquivado</p></main>;
  const column = columnOf(agent.state);
  const exited = agent.state === "exited";
  const shell = agent.kind === "shell";
  const time = elapsed(agent.state_since, now);
  const who = agent.bot ?? agent.kind;

  const send = () => {
    if (!reply.trim()) return;
    api
      .instruct(id, reply)
      .then(() => (setReply(""), toast({ text: `Instrução enviada para ${who}.` })))
      .catch((e) => fail(e, "A instrução não foi enviada"));
  };

  return (
    <main className="shell">
      <header className="top">
        <button className="btn" aria-label="Voltar ao board" style={{ width: 32, padding: 0, justifyContent: "center" }} onClick={() => open({ name: "board" })}>
          <ArrowLeft size={16} />
        </button>
        <Avatar bot={agent.bot} />
        <div style={{ minWidth: 0, display: "flex", flexDirection: "column" }}>
          <h1 className="ell" style={{ fontSize: 16, lineHeight: 1.3 }}>{agent.title || "sem título"}</h1>
          <span className="meta ell">{who} · {baseName(agent.project)}{agent.branch && ` · ${agent.branch}`}</span>
        </div>
        <span style={{ marginLeft: "auto" }} />
        <span className="row" style={{ gap: 6, height: 26, padding: "0 10px", borderRadius: 99, fontWeight: 600, fontSize: 13, whiteSpace: "nowrap", ...CHIP[column] }}>
          <span className={`dot ${column}`} />
          {exited ? `Encerrado (código ${agent.exit_code ?? "?"})` : `${STATE_NAMES[column]} · ${column === "turn" ? `há ${time}` : time}`}
        </span>
        {column === "working" && !shell && (
          <button className="btn sm" onClick={() => api.pause(id).catch((e) => fail(e))}><Pause size={14} />Pausar</button>
        )}
        {!exited && <button className="btn sm ghost" onClick={() => void api.kill(id)}>Encerrar</button>}
      </header>
      <div style={{ flex: 1, minHeight: 0, display: "flex" }}>
        <div style={{ flex: 1, minWidth: 0, display: "flex", flexDirection: "column" }}>
          {!shell && (
            <div className="row" style={{ gap: 4, padding: "0 16px", height: 44, borderBottom: "1px solid var(--line)", flex: "none" }}>
              <button className={`tab ${tab === "term" ? "on" : ""}`} onClick={() => setTab("term")}>Terminal</button>
              <button className={`tab ${tab === "diff" ? "on" : ""}`} onClick={() => setTab("diff")}>
                Diff
                {(agent.added > 0 || agent.removed > 0) && (
                  <span className="mono" style={{ fontSize: 12 }}>
                    <span style={{ color: "var(--done)" }}>+{agent.added}</span> <span style={{ color: "var(--del)" }}>−{agent.removed}</span>
                  </span>
                )}
              </button>
            </div>
          )}
          {tab === "diff" && (column === "done" || column === "idle") && agent.worktree && (agent.added > 0 || agent.removed > 0) && (
            <div className="banner" style={{ background: "var(--done-soft)" }}>
              <span className="dot done" />
              <strong style={{ fontWeight: 600 }}>Pronto para revisão.</strong>
              <span style={{ marginLeft: "auto" }} />
              {!exited && <button className="btn sm" onClick={() => (setTab("term"), setReply("Ajuste: "))}>Pedir ajustes</button>}
              <button className="btn sm white" onClick={() => setMerging(true)}>Aprovar e mergear</button>
            </div>
          )}
          {tab === "term" || shell ? <Terminal id={id} /> : <DiffView id={id} />}
          {exited ? (
            <Ended agent={agent} />
          ) : (
            !shell && (
              <div className="composer">
                {agent.question && <AgentQuestion key={agent.question.id} agent={agent} />}
                <form className="row" style={{ gap: 8 }} onSubmit={(e) => (e.preventDefault(), send())}>
                  <input
                    aria-label={`Mensagem para ${who}`}
                    className="field"
                    style={{ flex: 1 }}
                    value={reply}
                    onChange={(e) => setReply(e.target.value)}
                    placeholder={agent.question ? "Ou responda com outra instrução…" : `Mandar uma instrução para ${who}…`}
                  />
                  <button className="btn" style={{ height: 36 }}>Enviar<span className="kbd">Enter</span></button>
                </form>
              </div>
            )
          )}
        </div>
        <aside className="side-panel" aria-label="Detalhes e conversa">
          <div style={{ padding: 16, borderBottom: "1px solid var(--line)", display: "grid", gridTemplateColumns: "auto minmax(0,1fr)", gap: "6px 14px", fontSize: 13 }}>
            <span className="muted">{agent.worktree ? "Worktree" : "Pasta"}</span>
            <span className="mono ell" style={{ fontSize: 12 }} title={agent.cwd}>{agent.cwd}</span>
            <span className="muted">Branch</span>
            <span className="mono ell" style={{ fontSize: 12 }}>{agent.branch ?? "sem git"}</span>
            {!shell && (
              <>
                <span className="muted">Subagentes</span>
                <span>{agent.subagents ? `${agent.subagents} rodando` : "nenhum"}</span>
              </>
            )}
            <span className="muted">Iniciado</span>
            <span>{agent.created_at ? new Date(agent.created_at).toLocaleString("pt-BR", { dateStyle: "short", timeStyle: "short" }) : "—"}</span>
          </div>
          {!shell && (
            <>
              <div className="row" style={{ height: 44, padding: "0 16px", borderBottom: "1px solid var(--line)", flex: "none", fontWeight: 600 }}>
                Conversa dos bots<span className="meta" style={{ marginLeft: "auto", fontWeight: 400 }}>{messages.length}</span>
              </div>
              <div style={{ flex: 1, overflow: "auto", display: "flex", flexDirection: "column", gap: 18, padding: 16 }}>
                <Thread messages={messages} />
              </div>
            </>
          )}
        </aside>
      </div>
      {merging && <MergeDialog agent={agent} onClose={() => setMerging(false)} />}
    </main>
  );
}

/** Rodapé de um agente encerrado: arquivar, com ou sem o worktree. */
function Ended({ agent }: { agent: Agent }) {
  const { open, fail, toast } = useApp.getState();
  const [dirty, setDirty] = useState<string[]>([]);
  const [confirming, setConfirming] = useState(false);
  useEffect(() => {
    api.uncommitted(agent.id).then(setDirty).catch(() => setDirty([]));
  }, [agent.id]);

  const archive = (removeWorktree: boolean, force = false) =>
    api
      .archive(agent.id, removeWorktree, force)
      .then(() => {
        open({ name: "board" });
        toast({
          text: removeWorktree ? "Agente arquivado e worktree removido." : "Agente arquivado.",
          undo: removeWorktree ? undefined : () => void api.unarchive(agent.id).catch((e) => fail(e)),
        });
      })
      .catch((e) => fail(e, "Não foi possível arquivar"));

  return (
    <div className="composer" style={{ flexDirection: "row", alignItems: "center" }}>
      <div style={{ marginRight: "auto", fontSize: 13 }}>
        <span className="muted">O processo terminou. A branch e os arquivos continuam no disco.</span>{" "}
        {dirty.length > 0 && <span className="err">{dirty.length} arquivos sem commit.</span>}
      </div>
      <button className="btn" onClick={() => archive(false)}>Arquivar</button>
      {agent.worktree && (
        <button className="btn danger" onClick={() => (dirty.length ? setConfirming(true) : archive(true))}>
          Arquivar e remover worktree
        </button>
      )}
      {confirming && (
        <Dialog label="Remover worktree" width={480} top={160} onClose={() => setConfirming(false)}>
          <div className="dhead">
            <div style={{ flex: 1 }}>
              <h2>Apagar as mudanças sem commit?</h2>
              <span className="muted" style={{ fontSize: 13 }}>Não dá para desfazer. A branch continua.</span>
            </div>
            <CloseButton onClick={() => setConfirming(false)} />
          </div>
          <div className="dbody">
            <div className="files" style={{ maxHeight: 200, overflow: "auto" }}>
              {dirty.map((f) => <div key={f}>{f}</div>)}
            </div>
          </div>
          <div className="dfoot">
            <button className="btn ghost" onClick={() => setConfirming(false)}>Cancelar</button>
            <button className="btn danger solid" onClick={() => archive(true, true)}>Apagar e remover</button>
          </div>
        </Dialog>
      )}
    </div>
  );
}
