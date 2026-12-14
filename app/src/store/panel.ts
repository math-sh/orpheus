// The panel on the right of the agent view: its tabs and its sizes.

import type { Agent } from "../lib/ipc";

export type PanelTab = "info" | "diff" | "pr";

/** Below this window width the panel opens over the terminal. */
export const NARROW = "(max-width: 1099px)";
export const MIN_PANEL = 300;
/** What a docked panel leaves to the terminal when it is dragged. */
export const MIN_TERMINAL = 320;

/** The diff needs more room, so it has a width of its own. */
export type WidthKey = "info" | "diff";
export const widthKey = (tab: PanelTab): WidthKey => (tab === "diff" ? "diff" : "info");

export interface PanelPrefs {
  info: number;
  diff: number;
  open: boolean;
}

export const DEFAULT_PREFS: PanelPrefs = { info: 380, diff: 640, open: true };

/** A plain terminal has nothing to compare; only a worktree has a branch to propose. */
export function tabsOf(agent: Pick<Agent, "kind" | "worktree">): PanelTab[] {
  if (agent.kind === "shell") return ["info"];
  return agent.worktree ? ["info", "diff", "pr"] : ["info", "diff"];
}

/** The width while the divider, on the panel's left, is at `x`. `room` is the width both sides share. */
export function resized(startWidth: number, startX: number, x: number, room: number): number {
  const max = Math.max(MIN_PANEL, room - MIN_TERMINAL);
  return Math.round(Math.min(max, Math.max(MIN_PANEL, startWidth + startX - x)));
}

/** What was stored, with the defaults in place of anything unusable. */
export function parsePrefs(stored: string | null): PanelPrefs {
  let value: Partial<Record<keyof PanelPrefs, unknown>> = {};
  try {
    value = JSON.parse(stored ?? "{}") ?? {};
  } catch {
    // Not JSON: start over.
  }
  const width = (w: unknown, fallback: number) => (typeof w === "number" && w >= MIN_PANEL ? w : fallback);
  return {
    info: width(value.info, DEFAULT_PREFS.info),
    diff: width(value.diff, DEFAULT_PREFS.diff),
    open: typeof value.open === "boolean" ? value.open : DEFAULT_PREFS.open,
  };
}

const KEY = "agent-panel";

export function loadPrefs(): PanelPrefs {
  try {
    return parsePrefs(localStorage.getItem(KEY));
  } catch {
    return DEFAULT_PREFS;
  }
}

export function savePrefs(change: Partial<PanelPrefs>): void {
  try {
    localStorage.setItem(KEY, JSON.stringify({ ...loadPrefs(), ...change }));
  } catch {
    // The sizes are only a convenience.
  }
}
