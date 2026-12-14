import { describe, expect, it } from "vitest";
import { DEFAULT_PREFS, MIN_PANEL, parsePrefs, resized, tabsOf, widthKey } from "./panel";

describe("panel", () => {
  it("has the tabs the task can fill", () => {
    expect(tabsOf({ kind: "claude", worktree: "/w" })).toEqual(["info", "diff", "pr"]);
    expect(tabsOf({ kind: "codex", worktree: null })).toEqual(["info", "diff"]);
    expect(tabsOf({ kind: "shell", worktree: "/w" })).toEqual(["info"]);
  });

  it("keeps one width for the diff and one for the rest", () => {
    expect(widthKey("diff")).toBe("diff");
    expect(widthKey("pr")).toBe(widthKey("info"));
  });

  it("grows to the left and keeps both sides usable", () => {
    expect(resized(380, 1000, 900, 1400)).toBe(480);
    expect(resized(380, 1000, 1300, 1400)).toBe(MIN_PANEL);
    expect(resized(380, 1000, 0, 1400)).toBe(1080);
    expect(resized(380, 1000, 0, 500)).toBe(MIN_PANEL);
  });

  it("reads stored sizes, ignoring what is unusable", () => {
    expect(parsePrefs(null)).toEqual(DEFAULT_PREFS);
    expect(parsePrefs("nonsense")).toEqual(DEFAULT_PREFS);
    expect(parsePrefs("null")).toEqual(DEFAULT_PREFS);
    expect(parsePrefs('{"info":420,"diff":"wide","open":false}')).toEqual({ info: 420, diff: 640, open: false });
    expect(parsePrefs('{"diff":10}').diff).toBe(640);
  });
});
