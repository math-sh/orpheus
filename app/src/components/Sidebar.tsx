import { open as pickFolder } from "@tauri-apps/plugin-dialog";
import { Bot, Columns3, Plus, Search } from "lucide-react";
import { useShallow } from "zustand/react/shallow";
import { api } from "../lib/ipc";
import { useApp } from "../store/app";
import { baseName, columnOf } from "../store/board";
import { Logo } from "./Sprite";

/** Escolhe uma pasta e a registra como projeto. */
export async function addProject(): Promise<string | null> {
  const path = await pickFolder({ directory: true });
  if (!path) return null;
  try {
    const root = await api.addProject(path);
    useApp.setState({ projects: await api.projects() });
    return root;
  } catch (e) {
    useApp.getState().fail(e, "Não foi possível adicionar o projeto");
    return null;
  }
}

export function Sidebar() {
  const agents = useApp(useShallow((s) => Object.values(s.agents)));
  const projects = useApp((s) => s.projects);
  const bots = useApp((s) => s.bots.length);
  const filter = useApp((s) => s.filter);
  const view = useApp((s) => s.view.name);
  const { open, jumpOldest } = useApp.getState();
  const count = (column: string) => agents.filter((a) => columnOf(a.state) === column).length;
  const turns = count("turn");
  const working = count("working");

  return (
    <nav aria-label="Navegação" className="side">
      <div className="row" style={{ gap: 10, padding: "0 6px", height: 36, flex: "none" }}>
        <Logo waiting={turns > 0} />
        <span style={{ fontSize: 18, fontWeight: 600, letterSpacing: "-.03em" }}>orpheus</span>
      </div>
      <div style={{ display: "flex", flexDirection: "column", gap: 8 }}>
        <button className="btn white" style={{ justifyContent: "space-between", width: "100%" }} onClick={() => useApp.setState({ modal: "new" })}>
          <span className="row"><Plus size={16} />Nova tarefa</span>
          <span className="kbd">Ctrl N</span>
        </button>
        <button className="btn" style={{ justifyContent: "space-between", width: "100%", color: "var(--muted)" }} onClick={() => useApp.setState({ modal: "palette" })}>
          <span className="row"><Search size={16} />Buscar</span>
          <span className="kbd">Ctrl K</span>
        </button>
      </div>
      <div style={{ display: "flex", flexDirection: "column", gap: 2 }}>
        <button className={`nav ${view === "board" && !filter ? "on" : ""}`} onClick={() => (useApp.setState({ filter: null }), open({ name: "board" }))}>
          <Columns3 size={16} />Board<span className="n">{agents.length}</span>
        </button>
        <button className="nav" style={{ color: "var(--text)" }} onClick={jumpOldest}>
          <span className="dot turn" style={{ margin: "0 4px" }} />Sua vez<span className="n turn">{turns}</span>
        </button>
        <button className={`nav ${view === "bots" ? "on" : ""}`} onClick={() => open({ name: "bots" })}>
          <Bot size={16} />Bots<span className="n">{bots}</span>
        </button>
      </div>
      <div style={{ display: "flex", flexDirection: "column", gap: 2 }}>
        <span className="grp">Projetos</span>
        {projects.map((p) => (
          <button
            key={p}
            title={p}
            className={`nav ${filter === p ? "on" : ""}`}
            aria-pressed={filter === p}
            onClick={() => (open({ name: "board" }), useApp.setState({ filter: filter === p ? null : p }))}
          >
            <span className="pmark">{baseName(p)[0]?.toUpperCase()}</span>
            <span className="ell">{baseName(p)}</span>
            <span className="n">{agents.filter((a) => a.project === p).length}</span>
          </button>
        ))}
        <button className="nav" style={{ color: "var(--faint)" }} onClick={() => void addProject()}>
          <Plus size={16} />Adicionar projeto
        </button>
      </div>
      <div style={{ marginTop: "auto", display: "flex", alignItems: "center", gap: 10, padding: 10, borderRadius: 10, border: "1px solid var(--line)", background: "var(--s1)" }}>
        <span className={`dot ${working > 0 ? "working" : "idle"}`} />
        <span className="muted" style={{ fontSize: 13 }}>{working} trabalhando agora</span>
      </div>
    </nav>
  );
}
