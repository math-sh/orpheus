import { create } from "zustand";
import { api, type Bot, type HubEvent } from "../lib/ipc";
import { type Data, longestWaiting, reduce } from "./board";

export type View = { name: "board" } | { name: "agent"; id: string; tab?: "term" | "diff" } | { name: "bots"; bot?: string };
export type Modal = "new" | "palette" | null;

export interface Toast {
  id: number;
  text: string;
  /** Erros têm detalhe e não somem sozinhos. */
  detail?: string;
  error?: boolean;
  undo?: () => void;
}

interface AppState extends Data {
  loaded: boolean;
  projects: string[];
  bots: Bot[];
  view: View;
  modal: Modal;
  filter: string | null;
  toasts: Toast[];
  apply: (event: HubEvent) => void;
  open: (view: View) => void;
  jumpOldest: () => void;
  refresh: () => Promise<void>;
  reloadBots: () => Promise<void>;
  toast: (toast: Omit<Toast, "id">) => void;
  dismiss: (id: number) => void;
  fail: (error: unknown, title?: string) => void;
}

let nextToast = 1;

export const useApp = create<AppState>((set, get) => ({
  agents: {},
  messages: [],
  loaded: false,
  projects: [],
  bots: [],
  view: { name: "board" },
  modal: null,
  filter: null,
  toasts: [],
  apply: (event) => set((s) => reduce(s, event)),
  open: (view) => {
    const current = get().view;
    // Sair de um agente pronto conta como "já vi".
    if (current.name === "agent" && !(view.name === "agent" && view.id === current.id)) {
      void api.markSeen(current.id);
    }
    set({ view, modal: null });
  },
  jumpOldest: () => {
    const next = longestWaiting(Object.values(get().agents));
    if (next) get().open({ name: "agent", id: next.id });
    else get().toast({ text: "Ninguém esperando por você agora." });
  },
  refresh: async () => {
    const [agents, messages, projects, bots] = await Promise.all([
      api.agents(),
      api.messages(),
      api.projects(),
      api.bots(),
    ]);
    set({ agents: Object.fromEntries(agents.map((a) => [a.id, a])), messages, projects, bots, loaded: true });
  },
  reloadBots: async () => set({ bots: await api.bots() }),
  toast: (toast) => {
    const id = nextToast++;
    // Erros empilham; o aviso comum substitui o anterior.
    set((s) => ({ toasts: [...s.toasts.filter((t) => t.error), { ...toast, id }] }));
    if (!toast.error) setTimeout(() => get().dismiss(id), 6000);
  },
  dismiss: (id) => set((s) => ({ toasts: s.toasts.filter((t) => t.id !== id) })),
  fail: (error, title = "Algo deu errado") => get().toast({ text: title, detail: String(error), error: true }),
}));
