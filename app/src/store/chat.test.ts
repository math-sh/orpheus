import { describe, expect, it } from "vitest";
import type { ChatEntry } from "../lib/ipc";
import { append, composed, type Item, parseMode, relative, settle, userCount, verb } from "./chat";

const user = (id: string, text: string): ChatEntry => ({ type: "user", id, text });
const tool: ChatEntry = { type: "tool", id: "t", name: "Bash", summary: "npm test", file: null };
const result: ChatEntry = { type: "result", id: "t", ok: true, output: "ok", note: "exit 0", added: 0, removed: 0 };

describe("append", () => {
  it("gives a call the result read later, leaving the rest untouched", () => {
    const first = append([], [user("u", "go"), tool]);
    const next = append(first, [result]);
    expect(next[0]).toBe(first[0]);
    expect(next[1].result).toBe(result);
    expect(next).toHaveLength(2);
  });

  it("skips what it already has and results of unknown calls", () => {
    const items = append([], [user("u", "go")]);
    expect(append(items, [user("u", "go"), result])).toHaveLength(1);
    expect(append(items, [])).toBe(items);
  });
});

describe("settle", () => {
  const items = (...texts: string[]): Item[] => append([], texts.map((t, i) => user(`${i}`, t)));
  const pending = (text: string, after = 0, id = 1) => ({ id, text, after });

  it("keeps a message until it shows up after being sent", () => {
    const waiting = [pending("again", 1)];
    expect(settle(waiting, items("again"))).toBe(waiting);
    expect(settle(waiting, items("again", "again"))).toEqual([]);
    expect(userCount(items("a", "b"))).toBe(2);
  });

  it("finds several messages that were joined into one, each once", () => {
    const waiting = [pending("fix it", 0, 1), pending("and test", 0, 2), pending("fix it", 0, 3)];
    expect(settle(waiting, items("fix it\nand test"))).toEqual([pending("fix it", 0, 3)]);
  });

  it("sees through the tag an image path becomes", () => {
    expect(settle([pending("look /a/b.png")], items("look [Image #1]"))).toEqual([]);
    expect(settle([pending("/a/b.png")], items("[Image #1]"))).toEqual([]);
  });
});

describe("composer and lines", () => {
  it("types the attachments after the text", () => {
    expect(composed("  see this ", ["/a.rs", "/my file"])).toBe('see this /a.rs "/my file"');
    expect(composed("", ["/a.rs"])).toBe("/a.rs");
    expect(composed("  ", [])).toBe("");
  });

  it("names tools and shortens paths inside the task", () => {
    expect(verb("Edit")).toBe("Edited");
    expect(verb("mcp__linear__list")).toBe("linear · list");
    expect(relative("/w/t/a.rs", "/w/t")).toBe("a.rs");
    expect(relative("/w/tx/a.rs", "/w/t")).toBe("/w/tx/a.rs");
  });

  it("shows the terminal unless chat was chosen", () => {
    expect(parseMode(null)).toBe("terminal");
    expect(parseMode("nonsense")).toBe("terminal");
    expect(parseMode("chat")).toBe("chat");
  });
});
