import { describe, expect, it } from "vitest";
import type { Agent, AgentState } from "../lib/ipc";
import { elapsed, groupByColumn, longestWaiting, parsePatch, reduce, search, slugify } from "./board";

const agent = (id: string, state: AgentState, since: number, title = id) =>
  ({ id, state, state_since: since, title, kind: "claude", bot: null, project: "/p", branch: null }) as Agent;

describe("board", () => {
  it("separa por estado: o mais antigo primeiro só em Sua vez", () => {
    const cols = groupByColumn([
      agent("novo", "needs_you", 20),
      agent("antigo", "needs_you", 10),
      agent("velho", "done", 1),
      agent("recente", "done", 9),
      agent("x", "exited", 1),
    ]);
    expect(cols.turn.map((a) => a.id)).toEqual(["antigo", "novo"]);
    expect(cols.done.map((a) => a.id)).toEqual(["recente", "velho"]);
    expect(cols.idle.map((a) => a.id)).toEqual(["x"]);
  });

  it("acha quem espera há mais tempo", () => {
    expect(longestWaiting([agent("a", "done", 1)])).toBeUndefined();
    expect(longestWaiting([agent("a", "needs_you", 5), agent("b", "needs_you", 2)])?.id).toBe("b");
  });

  it("busca põe quem espera na frente", () => {
    const all = [agent("a", "done", 1, "corrigir fuso"), agent("b", "needs_you", 1, "Fuso do relatório")];
    expect(search(all, "fuso").map((a) => a.id)).toEqual(["b", "a"]);
    expect(search(all, "nada")).toEqual([]);
  });

  it("aplica eventos do hub", () => {
    let data = reduce({ agents: {}, messages: [] }, { type: "agent", agent: agent("a", "idle", 1) });
    expect(Object.keys(data.agents)).toEqual(["a"]);
    data = reduce(data, { type: "removed", id: "a" });
    expect(data.agents).toEqual({});
  });

  it("numera as linhas do diff por arquivo", () => {
    const files = parsePatch(
      "diff --git a/a.ts b/a.ts\n--- a/a.ts\n+++ b/a.ts\n@@ -3,2 +3,2 @@\n igual\n-velho\n+novo\ndiff --git a/b b/b\nnew file (1 linhas)\n+um\n",
    );
    expect(files.get("a.ts")!.map((l) => [l.kind, l.old, l.new])).toEqual([
      ["hunk", "", ""],
      ["context", "3", "3"],
      ["del", "4", ""],
      ["add", "", "4"],
    ]);
    expect(files.get("b")).toEqual([{ kind: "add", old: "", new: "1", text: "+um" }]);
  });

  it("formata o tempo e a branch", () => {
    expect(elapsed(0, 59_000)).toBe("agora");
    expect(elapsed(0, 3_700_000)).toBe("1h");
    expect(slugify("Corrigir a sessão!")).toBe("corrigir-a-sessao");
  });
});
