import { Plus } from "lucide-react";
import { useEffect, useState } from "react";
import { BotForm, DeleteBot } from "../components/BotForm";
import { Avatar, Filo } from "../components/Sprite";
import { api, type Bot } from "../lib/ipc";
import { useApp } from "../store/app";
import { columnOf } from "../store/board";

export function Bots({ initial }: { initial?: string }) {
  const bots = useApp((s) => s.bots);
  const agents = useApp((s) => s.agents);
  const messages = useApp((s) => s.messages);
  const { fail, toast, reloadBots, open } = useApp.getState();
  const [selected, setSelected] = useState(initial);
  const [file, setFile] = useState<"SOUL.md" | "MEMORY.md">("SOUL.md");
  const [draft, setDraft] = useState<string | null>(null);
  const [form, setForm] = useState<"new" | "edit" | null>(null);
  const [deleting, setDeleting] = useState<Bot>();
  const bot = bots.find((b) => b.name === selected) ?? bots[0];

  // Os arquivos podem ter sido editados por fora (um bot escreve na própria memória).
  useEffect(() => {
    reloadBots().catch((e) => fail(e));
  }, [reloadBots, fail]);

  const text = bot ? (file === "SOUL.md" ? bot.soul : bot.memory) : "";
  const save = () => {
    if (!bot || draft === null) return;
    api
      .saveBotDoc(bot.name, file, draft)
      .then(reloadBots)
      .then(() => (setDraft(null), toast({ text: `${file} de ${bot.name} salvo.` })))
      .catch((e) => fail(e, "O arquivo não foi salvo"));
  };

  const threads = new Map<string, typeof messages>();
  for (const m of messages) threads.set(m.thread, [...(threads.get(m.thread) ?? []), m]);

  return (
    <main className="shell">
      <header className="top">
        <h1>Bots</h1>
        <span className="meta">{bots.length ? `${bots.length} criados` : ""}</span>
        <span style={{ marginLeft: "auto" }} />
        <button className="btn white" onClick={() => setForm("new")}><Plus size={16} />Novo bot</button>
      </header>
      {!bot ? (
        <div style={{ flex: 1, display: "flex" }}>
          <div style={{ margin: "auto", display: "flex", flexDirection: "column", alignItems: "center", gap: 14, textAlign: "center", maxWidth: 420 }}>
            <Filo pose="sleep" scale={6} />
            <h2 style={{ fontSize: 20, fontWeight: 600 }}>Nenhum bot ainda</h2>
            <p className="muted">Um bot é um agente com um papel e memória próprios, que pode conversar com os outros.</p>
            <button className="btn white" onClick={() => setForm("new")}>Criar bot</button>
          </div>
        </div>
      ) : (
        <div style={{ flex: 1, minHeight: 0, display: "flex" }}>
          <div style={{ width: 260, flex: "none", borderRight: "1px solid var(--line)", padding: 12, display: "flex", flexDirection: "column", gap: 8, overflow: "auto" }}>
            {bots.map((b) => (
              <button key={b.name} className={`botcard ${b.name === bot.name ? "on" : ""}`} style={{ flex: "none" }} onClick={() => (setSelected(b.name), setDraft(null))}>
                <Avatar bot={b.name} size={48} />
                <span style={{ minWidth: 0 }}>
                  <span className="mono ell" style={{ display: "block", fontWeight: 600 }}>{b.name}</span>
                  <span className="muted ell" style={{ display: "block", fontSize: 13 }}>{b.role || b.agent}</span>
                </span>
                <span className="meta" style={{ marginLeft: "auto" }} title="agentes rodando">
                  {Object.values(agents).filter((a) => a.bot === b.name && columnOf(a.state) !== "idle").length || ""}
                </span>
              </button>
            ))}
          </div>
          <div style={{ flex: 1, minWidth: 0, display: "flex", flexDirection: "column" }}>
            <div className="row" style={{ gap: 4, padding: "0 16px", height: 44, borderBottom: "1px solid var(--line)", flex: "none" }}>
              {(["SOUL.md", "MEMORY.md"] as const).map((f) => (
                <button key={f} className={`tab ${file === f ? "on" : ""}`} onClick={() => (setFile(f), setDraft(null))}>
                  <span className="mono">{f}</span>
                </button>
              ))}
              <span style={{ marginLeft: "auto" }} />
              {draft === null ? (
                <>
                  <button className="btn sm ghost" onClick={() => setForm("edit")}>Configurar</button>
                  <button className="btn sm" onClick={() => setDraft(text)}>Editar</button>
                </>
              ) : (
                <>
                  <button className="btn sm ghost" onClick={() => setDraft(null)}>Cancelar</button>
                  <button className="btn sm white" onClick={save}>Salvar</button>
                </>
              )}
            </div>
            <div style={{ flex: 1, minHeight: 0, overflow: "auto", padding: "20px 24px" }}>
              {draft === null ? (
                <pre className="doc">{text || "vazio"}</pre>
              ) : (
                <textarea aria-label={`Editar ${file}`} className="docedit" value={draft} autoFocus onChange={(e) => setDraft(e.target.value)} />
              )}
            </div>
          </div>
          <aside className="side-panel" aria-label="Conversas recentes">
            <div className="row" style={{ height: 44, padding: "0 16px", borderBottom: "1px solid var(--line)", flex: "none", fontWeight: 600 }}>Conversas recentes</div>
            <div style={{ flex: 1, overflow: "auto", display: "flex", flexDirection: "column", gap: 8, padding: 12 }}>
              {[...threads.values()]
                .filter((t) => t.some((m) => m.from_name === `bot:${bot.name}` || m.to_name === `bot:${bot.name}`))
                .reverse()
                .map((t) => {
                  const last = t[t.length - 1];
                  const target = [last.to_agent, last.from_agent].find((id) => agents[id]);
                  return (
                    <article key={last.thread} className="card" style={{ padding: 12 }}>
                      <span className="meta">{[...new Set(t.map((m) => m.from_name.replace("bot:", "")))].join(" · ")}</span>
                      <button className="stretch" style={{ fontSize: 14 }} disabled={!target} onClick={() => target && open({ name: "agent", id: target })}>
                        {t[0].subject || "conversa"}
                      </button>
                      <span className="clamp muted" style={{ fontSize: 13 }}>{last.body}</span>
                    </article>
                  );
                })}
              {threads.size === 0 && <span className="meta">nenhuma conversa</span>}
            </div>
          </aside>
        </div>
      )}
      {form && (
        <BotForm
          bot={form === "edit" ? bot : undefined}
          onClose={() => setForm(null)}
          onSaved={(name) => (setSelected(name), setForm(null))}
          onDelete={() => (setForm(null), setDeleting(bot))}
        />
      )}
      {deleting && <DeleteBot bot={deleting} onClose={() => setDeleting(undefined)} />}
    </main>
  );
}
