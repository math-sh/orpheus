// Regras do board sem React, para poderem ser testadas.
import type { Agent, AgentState, HubEvent, Message } from "../lib/ipc";

export type ColumnId = "turn" | "working" | "done" | "idle";

export const COLUMNS: { id: ColumnId; title: string; empty: string }[] = [
  { id: "turn", title: "Sua vez", empty: "Ninguém esperando por você." },
  { id: "working", title: "Trabalhando", empty: "Nenhum agente rodando." },
  { id: "done", title: "Prontos", empty: "Nada para revisar." },
  { id: "idle", title: "Ociosos", empty: "Ninguém parado." },
];

export const STATE_NAMES: Record<ColumnId, string> = {
  turn: "Sua vez",
  working: "Trabalhando",
  done: "Pronto",
  idle: "Ocioso",
};

export function columnOf(state: AgentState): ColumnId {
  switch (state) {
    case "needs_you":
      return "turn";
    case "starting":
    case "working":
      return "working";
    case "done":
      return "done";
    default:
      return "idle";
  }
}

export function groupByColumn(agents: Agent[]): Record<ColumnId, Agent[]> {
  const out: Record<ColumnId, Agent[]> = { turn: [], working: [], done: [], idle: [] };
  for (const a of agents) out[columnOf(a.state)].push(a);
  for (const [column, list] of Object.entries(out)) {
    // Quem espera há mais tempo vem primeiro; nas outras colunas, o mais recente.
    list.sort((a, b) => (column === "turn" ? a.state_since - b.state_since : b.state_since - a.state_since));
  }
  return out;
}

export function longestWaiting(agents: Agent[]): Agent | undefined {
  return groupByColumn(agents).turn[0];
}

export function search(agents: Agent[], query: string): Agent[] {
  const q = query.trim().toLowerCase();
  const rank = (a: Agent) => (a.state === "needs_you" ? 0 : 1);
  return agents
    .filter((a) =>
      `${a.title} ${a.bot ?? a.kind} ${baseName(a.project)} ${a.branch ?? ""}`.toLowerCase().includes(q),
    )
    .sort((a, b) => rank(a) - rank(b));
}

export function elapsed(since: number, now: number): string {
  const m = Math.floor(Math.max(0, now - since) / 60_000);
  if (m < 1) return "agora";
  if (m < 60) return `${m}min`;
  if (m < 1440) return `${Math.floor(m / 60)}h`;
  return `${Math.floor(m / 1440)}d`;
}

export const baseName = (path: string) => path.split("/").filter(Boolean).pop() ?? path;

/** O mesmo resumo que o núcleo usa para nomear a branch. */
export function slugify(title: string): string {
  return (
    title
      .toLowerCase()
      .normalize("NFD")
      .replace(/[̀-ͯ]/g, "")
      .replace(/[^a-z0-9]+/g, "-")
      .slice(0, 40)
      .replace(/^-+|-+$/g, "") || "tarefa"
  );
}

export interface DiffLine {
  kind: "add" | "del" | "hunk" | "context";
  old: string;
  new: string;
  text: string;
}

/** Separa o patch por arquivo, numerando as linhas dos dois lados. */
export function parsePatch(patch: string): Map<string, DiffLine[]> {
  const files = new Map<string, DiffLine[]>();
  let lines: DiffLine[] = [];
  let oldNo = 0;
  let newNo = 0;
  let inHunk = false;
  for (const text of patch.split("\n")) {
    const file = /^diff --git a\/.* b\/(.*)$/.exec(text);
    if (file) {
      lines = [];
      files.set(file[1], lines);
      inHunk = false;
      continue;
    }
    const hunk = /^@@ -(\d+)(?:,\d+)? \+(\d+)/.exec(text);
    if (hunk) {
      [oldNo, newNo, inHunk] = [Number(hunk[1]), Number(hunk[2]), true];
      lines.push({ kind: "hunk", old: "", new: "", text });
    } else if (text.startsWith("new file (")) {
      // Arquivo ainda fora do git: o núcleo manda o conteúdo sem cabeçalho de trecho.
      [newNo, inHunk] = [1, true];
    } else if (!inHunk || text === "") {
      continue;
    } else if (text.startsWith("+")) {
      lines.push({ kind: "add", old: "", new: String(newNo++), text });
    } else if (text.startsWith("-")) {
      lines.push({ kind: "del", old: String(oldNo++), new: "", text });
    } else if (text.startsWith(" ")) {
      lines.push({ kind: "context", old: String(oldNo++), new: String(newNo++), text });
    }
  }
  return files;
}

export interface Data {
  agents: Record<string, Agent>;
  messages: Message[];
}

export function reduce(data: Data, event: HubEvent): Data {
  switch (event.type) {
    case "agent":
      return { ...data, agents: { ...data.agents, [event.agent.id]: event.agent } };
    case "removed": {
      const agents = { ...data.agents };
      delete agents[event.id];
      return { ...data, agents };
    }
    case "message":
      return data.messages.some((m) => m.id === event.message.id)
        ? data
        : { ...data, messages: [...data.messages, event.message] };
  }
}
