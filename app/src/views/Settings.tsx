import { open as pickFolder } from "@tauri-apps/plugin-dialog";
import { ArrowLeft, Bell, Bot, Clock, Code, DollarSign, GitBranch, Keyboard, type LucideIcon, MinusCircle, Search, UserRound, Wrench, X } from "lucide-react";
import { type ReactNode, useEffect, useMemo, useRef, useState } from "react";
import { AgentIcon } from "../components/AgentIcon";
import { ModelChip, useCatalog } from "../components/ModelPicker";
import { api, type EditorProgress, type EditorStatus, type FoundEditor, type Price, type Settings } from "../lib/ipc";
import { useApp } from "../store/app";
import { KINDS } from "../store/board";
import { effortsFor } from "../store/models";
import { type Action, ACTIONS, bindings, comboOf } from "../store/shortcuts";

type Save = (change: Partial<Settings>) => Promise<unknown>;
type PageId = "agents" | "accounts" | "saving" | "autofix" | "workers" | "worktrees" | "editor" | "notifications" | "shortcuts" | "prices";

type Page = { id: PageId; title: string; hint: string; icon: LucideIcon; soon?: boolean };

const PAGES: Page[] = [
  { id: "agents", title: "Agents", hint: "Used by new tasks. A bot's own model and effort come first.", icon: Bot },
  { id: "accounts", title: "Accounts", hint: "Several accounts per provider. Planned, not built yet (roadmap 12).", icon: UserRound, soon: true },
  { id: "saving", title: "Token saving", hint: "For tasks started with “Save tokens”. The model and effort asked for a task still win; these come before the bot's.", icon: MinusCircle },
  { id: "autofix", title: "Auto-fix CI", hint: "Sends new failed checks and collaborators' review comments to the agent of a pull request, without being asked, up to 3 times. It spends tokens on its own.", icon: Wrench },
  { id: "workers", title: "Stuck workers", hint: "After this long without moving, a worker's coordinator is told.", icon: Clock },
  { id: "worktrees", title: "Worktrees", hint: "Where new worktrees are created. Existing worktrees stay where they are.", icon: GitBranch },
  { id: "editor", title: "Editor", hint: "Edit a task's files by hand: in your own editor, or in VS Code inside Orpheus.", icon: Code },
  { id: "notifications", title: "Notifications", hint: "Shown while Orpheus is open.", icon: Bell },
  { id: "shortcuts", title: "Shortcuts", hint: "Click one and press the new combination. Esc cancels.", icon: Keyboard },
  { id: "prices", title: "Prices", hint: "USD per million tokens, to estimate spend. Yours replace the built-in list prices. A model name ending in +long applies to very long prompts.", icon: DollarSign },
];

const GROUPS: [string, PageId[]][] = [
  ["Agents", ["agents", "accounts"]],
  ["Tasks", ["saving", "autofix", "workers", "worktrees", "editor"]],
  ["App", ["notifications", "shortcuts", "prices"]],
];

/** Every row the search can reach. `id` matches the row's `data-setting`. */
const INDEX: { id: string; page: PageId; label: string; words?: string }[] = [
  { id: "default-agent", page: "agents", label: "Default agent", words: "claude codex terminal" },
  { id: "claude-model", page: "agents", label: "Model, Claude Code", words: "opus sonnet haiku" },
  { id: "claude-effort", page: "agents", label: "Effort, Claude Code", words: "reasoning" },
  { id: "codex-model", page: "agents", label: "Model, Codex", words: "gpt" },
  { id: "codex-effort", page: "agents", label: "Effort, Codex", words: "reasoning" },
  { id: "saving-default", page: "saving", label: "Save tokens by default", words: "tokens" },
  { id: "saving-brief", page: "saving", label: "Ask for short answers", words: "brief" },
  { id: "saving-claude-model", page: "saving", label: "Model, Claude Code, when saving" },
  { id: "saving-claude-effort", page: "saving", label: "Effort, Claude Code, when saving" },
  { id: "saving-codex-model", page: "saving", label: "Model, Codex, when saving" },
  { id: "saving-codex-effort", page: "saving", label: "Effort, Codex, when saving" },
  { id: "saving-messages", page: "saving", label: "Messages per chat", words: "limits thread" },
  { id: "saving-agents", page: "saving", label: "Running agents", words: "limits live" },
  { id: "autofix-default", page: "autofix", label: "Turn auto-fix on for tasks with a worktree", words: "ci checks review comments spends tokens" },
  { id: "autofix-minutes", page: "autofix", label: "Minutes between looks", words: "github poll" },
  { id: "workers-waiting", page: "workers", label: "Minutes waiting", words: "answer coordinator" },
  { id: "workers-quiet", page: "workers", label: "Minutes quiet", words: "activity coordinator" },
  { id: "worktrees-folder", page: "worktrees", label: "Folder", words: "directory path" },
  { id: "editor-command", page: "editor", label: "Editor command", words: "zed code vscode cursor open external" },
  { id: "editor-server", page: "editor", label: "VS Code inside Orpheus", words: "download code-server web install remove" },
  { id: "notify-needs", page: "notifications", label: "When an agent needs me", words: "question permission" },
  { id: "notify-done", page: "notifications", label: "When an agent finishes" },
  ...ACTIONS.map((a) => ({ id: `shortcut-${a.id}`, page: "shortcuts" as PageId, label: a.label, words: "keys combination" })),
  { id: "prices-custom", page: "prices", label: "Set a price", words: "usd million tokens cost spend input output cache" },
];

const titleOf = (id: PageId) => PAGES.find((p) => p.id === id)!.title;

function matches(query: string) {
  const terms = query.toLowerCase().split(/\s+/).filter(Boolean);
  if (terms.length === 0) return [];
  return INDEX.filter((r) => {
    const hay = `${r.label} ${r.words ?? ""} ${titleOf(r.page)}`.toLowerCase();
    return terms.every((t) => hay.includes(t));
  });
}

export function SettingsView() {
  const settings = useApp((s) => s.settings);
  const { fail, apply, open } = useApp.getState();
  const [page, setPage] = useState<PageId>("agents");
  const [query, setQuery] = useState("");
  const [cursor, setCursor] = useState(0);
  const [hit, setHit] = useState<string | null>(null);
  const body = useRef<HTMLDivElement>(null);

  const save: Save = (change) =>
    api
      .saveSettings({ ...useApp.getState().settings, ...change })
      .then((saved) => apply({ type: "settings", settings: saved }))
      .catch((e) => fail(e, "The settings were not saved"));

  const results = useMemo(() => matches(query), [query]);
  const searching = query.trim() !== "";
  const shown = searching && results.length > 0 ? results : null;

  // Show the matched row: open its page, outline it and scroll to it.
  useEffect(() => {
    if (!hit) return;
    const row = body.current?.querySelector(`[data-setting="${hit}"]`);
    row?.scrollIntoView({ block: "center" });
  }, [hit, page]);

  const go = (id: PageId) => {
    setPage(id);
    setHit(null);
    body.current?.scrollTo({ top: 0 });
  };
  const choose = (r: (typeof INDEX)[number]) => {
    setPage(r.page);
    setHit(r.id);
  };
  const clear = () => {
    setQuery("");
    setCursor(0);
  };

  const onSearchKey = (e: React.KeyboardEvent) => {
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      if (query) clear();
      else (e.currentTarget as HTMLElement).blur();
    } else if (shown && e.key === "ArrowDown") {
      e.preventDefault();
      setCursor((c) => Math.min(c + 1, shown.length - 1));
    } else if (shown && e.key === "ArrowUp") {
      e.preventDefault();
      setCursor((c) => Math.max(c - 1, 0));
    } else if (shown && e.key === "Enter") {
      e.preventDefault();
      choose(shown[Math.min(cursor, shown.length - 1)]);
    }
  };

  const current = PAGES.find((p) => p.id === page)!;
  const ctx = { settings, save, hit };

  return (
    <div className="page" style={{ flex: 1, minWidth: 0 }}>
      <nav aria-label="Settings" className="setnav">
        <button type="button" className="btn ghost" style={{ justifyContent: "flex-start", padding: "0 8px", alignSelf: "flex-start" }} onClick={() => open({ name: "board" })}>
          <ArrowLeft size={14} aria-hidden />Back to app
        </button>
        <h1 style={{ fontSize: 18, fontWeight: 600, padding: "0 8px" }}>Settings</h1>
        <div role="search" className="setsearch">
          <Search size={14} aria-hidden style={{ color: "var(--faint)" }} />
          <input
            aria-label="Search settings"
            placeholder="Search settings"
            value={query}
            onChange={(e) => (setQuery(e.target.value), setCursor(0))}
            onKeyDown={onSearchKey}
          />
          {query && (
            <button type="button" className="btn sm ghost" aria-label="Clear search" style={{ height: 24, padding: "0 4px" }} onClick={clear}>
              <X size={13} aria-hidden />
            </button>
          )}
        </div>
        {searching ? (
          shown ? (
            <div style={{ display: "flex", flexDirection: "column", gap: 2, minWidth: 0 }} role="listbox" aria-label="Results">
              <span className="meta" style={{ padding: "0 10px" }}>
                {shown.length} {shown.length === 1 ? "result" : "results"} · ↑ ↓ Enter · Esc clears
              </span>
              {shown.map((r, i) => (
                <button
                  key={r.id}
                  type="button"
                  role="option"
                  aria-selected={i === cursor}
                  className={`hitrow ${i === cursor ? "on" : ""}`}
                  onMouseEnter={() => setCursor(i)}
                  onClick={() => choose(r)}
                >
                  <span>{r.label}</span>
                  <span className="meta">{titleOf(r.page)}</span>
                </button>
              ))}
            </div>
          ) : (
            <span className="hint" style={{ padding: "0 10px" }}>No settings match “{query.trim()}”.</span>
          )
        ) : (
          GROUPS.map(([group, ids]) => (
            <div key={group} style={{ display: "flex", flexDirection: "column", gap: 2, minWidth: 0 }}>
              <span className="grp">{group}</span>
              {ids.map((id) => {
                const p = PAGES.find((x) => x.id === id)!;
                return (
                  <button key={id} type="button" className={`nav ${page === id ? "on" : ""}`} aria-current={page === id ? "page" : undefined} onClick={() => go(id)}>
                    <p.icon size={15} aria-hidden />
                    {p.title}
                    {p.soon && <span className="kbd" style={{ marginLeft: "auto" }}>coming</span>}
                  </button>
                );
              })}
            </div>
          ))
        )}
      </nav>
      <main className="shell" style={{ margin: "8px 8px 8px 0" }}>
        {searching && !shown ? (
          <div className="empty" style={{ margin: 32, border: 0 }}>
            <span style={{ color: "var(--muted)" }}>No settings match “{query.trim()}”.</span>
            <button type="button" className="btn sm" onClick={clear}>Clear search</button>
          </div>
        ) : (
          <>
            <header className="sethead">
              <div style={{ maxWidth: 760, margin: "0 auto" }}>
                <div className="row">
                  <h2 style={{ fontSize: 18, fontWeight: 600, letterSpacing: "-.02em" }}>{current.title}</h2>
                  <span style={{ marginLeft: "auto" }} />
                  {!current.soon && <span className="meta">saved as you change them</span>}
                </div>
                <p style={{ fontSize: 13, color: "var(--muted)", marginTop: 2 }}>{current.hint}</p>
              </div>
            </header>
            <div ref={body} className="setbody">
              <div style={{ maxWidth: 760, margin: "0 auto", display: "flex", flexDirection: "column", gap: 24 }}>
                <PageBody page={page} {...ctx} />
              </div>
            </div>
          </>
        )}
      </main>
    </div>
  );
}

type Ctx = { settings: Settings; save: Save; hit: string | null };

function PageBody({ page, settings, save, hit }: Ctx & { page: PageId }) {
  const ctx = { settings, save, hit };
  const savingSave = (change: Partial<Settings["saving"]>) => save({ saving: { ...settings.saving, ...change } });
  switch (page) {
    case "agents":
      return (
        <>
          <Card>
            <Item id="default-agent" hit={hit} title="Default agent" desc="Selected when you open a new task.">
              {KINDS.map(([kind, label]) => (
                <Option key={kind} on={settings.default_agent === kind} onClick={() => save({ default_agent: kind })}>
                  <AgentIcon kind={kind} />{label}
                </Option>
              ))}
            </Item>
          </Card>
          {(["claude", "codex"] as const).map((kind) => (
            <AgentCard key={kind} kind={kind} settings={settings} save={save} hit={hit} prefix="" />
          ))}
          <Soon title="More agents">
            <SoonRow title="OpenCode" desc="Next built-in agents" tag="roadmap 9" />
            <SoonRow title="Gemini CLI" desc="Next built-in agents" tag="roadmap 9" />
            <SoonRow title="Your own agent" desc="Defined in ~/.orpheus/agents/<id>.toml" tag="roadmap 9" />
          </Soon>
        </>
      );
    case "accounts":
      return (
        <>
          <Card>
            <Item title="Claude Code" desc="Uses the login of the installed CLI." stack={false}>
              <span className="meta">today</span>
            </Item>
            <Item title="Codex" desc="Uses the login of the installed CLI." stack={false}>
              <span className="meta">today</span>
            </Item>
          </Card>
          <Soon title="Coming">
            <SoonRow title="Add several accounts per provider" tag="roadmap 12" />
            <SoonRow title="Choose one for each task" tag="roadmap 12" />
            <SoonRow title="Optionally move to the next one when a limit is reached" tag="roadmap 12" />
          </Soon>
        </>
      );
    case "saving":
      return (
        <>
          <Card>
            <Item id="saving-default" hit={hit} title="Save tokens by default" desc="Save tokens on new tasks and apply the limits to all.">
              <Toggle label="Save tokens by default" on={settings.saving.enabled} onClick={() => savingSave({ enabled: !settings.saving.enabled })} />
            </Item>
            <Item id="saving-brief" hit={hit} title="Ask for short answers">
              <Toggle label="Ask for short answers" on={settings.saving.brief} onClick={() => savingSave({ brief: !settings.saving.brief })} />
            </Item>
          </Card>
          {(["claude", "codex"] as const).map((kind) => (
            <AgentCard key={kind} kind={kind} settings={settings.saving} save={savingSave} hit={hit} prefix="saving-" note="when saving" />
          ))}
          <Group title="Limits">
            <Card>
              <Limit id="saving-messages" hit={hit} label="Messages per chat" desc="Between bots, at least 2." value={settings.saving.max_thread_messages} min={2} save={(n) => savingSave({ max_thread_messages: n })} />
              <Limit id="saving-agents" hit={hit} label="Running agents" desc="At least 1." value={settings.saving.max_live_agents} min={1} save={(n) => savingSave({ max_live_agents: n })} />
            </Card>
          </Group>
        </>
      );
    case "autofix":
      return (
        <Card>
          <Item id="autofix-default" hit={hit} title="On by default" desc="Turn it on for new tasks with a worktree.">
            <Toggle label="On by default" on={settings.auto_fix.enabled} onClick={() => save({ auto_fix: { ...settings.auto_fix, enabled: !settings.auto_fix.enabled } })} />
          </Item>
          <Limit id="autofix-minutes" hit={hit} label="Minutes between looks" desc="How often GitHub is asked." value={settings.auto_fix.minutes} min={1} save={(n) => save({ auto_fix: { ...settings.auto_fix, minutes: n } })} />
        </Card>
      );
    case "workers":
      return (
        <Card>
          <Limit id="workers-waiting" hit={hit} label="Minutes waiting" desc="The worker is waiting for an answer." value={settings.workers.waiting_minutes} min={1} save={(n) => save({ workers: { ...settings.workers, waiting_minutes: n } })} />
          <Limit id="workers-quiet" hit={hit} label="Minutes quiet" desc="The worker shows no activity." value={settings.workers.quiet_minutes} min={1} save={(n) => save({ workers: { ...settings.workers, quiet_minutes: n } })} />
        </Card>
      );
    case "worktrees":
      return (
        <>
          <Card>
            <Item id="worktrees-folder" hit={hit} title="Folder" stack>
              <div className="pathbox mono" title={settings.worktrees_dir ?? undefined}>
                <span className="ell">{settings.worktrees_dir ?? "~/.orpheus/worktrees (default)"}</span>
              </div>
              <button
                type="button"
                className="btn sm"
                style={{ height: 32 }}
                onClick={async () => {
                  const dir = await pickFolder({ directory: true });
                  if (dir) void save({ worktrees_dir: dir });
                }}
              >
                Choose…
              </button>
              {settings.worktrees_dir && (
                <button type="button" className="btn sm ghost" style={{ height: 32 }} onClick={() => save({ worktrees_dir: null })}>
                  Use default
                </button>
              )}
            </Item>
          </Card>
          <Soon title="Cleanup">
            <SoonRow title="Clean up old worktrees" desc="Lists the worktrees of archived and merged tasks with size and git state, with a preview before removing. Branches with unmerged commits are never deleted." tag="roadmap 11" />
          </Soon>
        </>
      );
    case "editor":
      return <EditorPage {...ctx} />;
    case "notifications":
      return (
        <Card>
          <Item id="notify-needs" hit={hit} title="When an agent needs me" desc="A question or a permission is waiting.">
            <Toggle label="When an agent needs me" on={settings.notifications.needs_you} onClick={() => save({ notifications: { ...settings.notifications, needs_you: !settings.notifications.needs_you } })} />
          </Item>
          <Item id="notify-done" hit={hit} title="When an agent finishes">
            <Toggle label="When an agent finishes" on={settings.notifications.done} onClick={() => save({ notifications: { ...settings.notifications, done: !settings.notifications.done } })} />
          </Item>
        </Card>
      );
    case "shortcuts":
      return (
        <Card>
          {ACTIONS.map((a) => (
            <Shortcut key={a.id} action={a.id} label={a.label} custom={settings.shortcuts} save={save} hit={hit} />
          ))}
        </Card>
      );
    case "prices":
      return <Prices {...ctx} custom={settings.prices} />;
  }
}

const mb = (bytes: number) => `${Math.round(bytes / 1_000_000)} MB`;

function EditorPage({ settings, save, hit }: Ctx) {
  const { fail } = useApp.getState();
  const [found, setFound] = useState<FoundEditor[]>([]);
  const [status, setStatus] = useState<EditorStatus | null>(null);
  const [progress, setProgress] = useState<EditorProgress | null>(null);
  const [busy, setBusy] = useState(false);
  const [command, setCommand] = useState(settings.editor.open_command ?? "");
  const [server, setServer] = useState(settings.editor.server_path ?? "");
  useEffect(() => setCommand(settings.editor.open_command ?? ""), [settings.editor.open_command]);
  useEffect(() => setServer(settings.editor.server_path ?? ""), [settings.editor.server_path]);

  const refresh = () => api.editorStatus().then(setStatus).catch(() => {});
  useEffect(() => {
    void api.detectEditors().then(setFound);
    void refresh();
    const stop = api.onEditorProgress(setProgress);
    return () => void stop.then((off) => off());
  }, []);
  // The server path changes what is installed.
  useEffect(() => void refresh(), [settings.editor.server_path]);

  const editor = (change: Partial<Settings["editor"]>) => save({ editor: { ...settings.editor, ...change } });
  const commit = (key: "open_command" | "server_path", text: string) => {
    const value = text.trim() || null;
    if (value !== settings.editor[key]) void editor({ [key]: value });
  };
  const run = (job: Promise<unknown>) => {
    setBusy(true);
    job.catch((e) => fail(e)).finally(() => (setBusy(false), setProgress(null), void refresh()));
  };
  const downloading = busy || status?.installing;
  const chosen = settings.editor.open_command ?? found[0]?.command;

  return (
    <>
      <Card>
        <Item id="editor-command" hit={hit} title="Editor command" desc="Opens the task's folder: “Open in editor” in a task. Empty uses the first editor found." stack>
          <input
            aria-label="Editor command"
            className="field mono"
            style={{ width: "100%" }}
            placeholder={found[0]?.command ?? "zed"}
            value={command}
            onChange={(e) => setCommand(e.target.value)}
            onBlur={() => commit("open_command", command)}
            onKeyDown={(e) => e.key === "Enter" && e.currentTarget.blur()}
          />
        </Item>
        <Item title="Found on this computer" stack>
          {found.length === 0 && <span className="hint" style={{ color: "var(--muted)" }}>Nothing found. Type the command above.</span>}
          <div style={{ display: "flex", flexDirection: "column", gap: 6, width: "100%" }}>
            {found.map((f) => (
              <div key={f.id} className="row" style={{ gap: 10 }}>
                <span style={{ fontWeight: 500, width: 110 }}>{f.label}</span>
                <span className="meta mono ell" style={{ flex: 1 }} title={f.command}>{f.command}</span>
                {chosen === f.command ? (
                  <span className="kbd">default</span>
                ) : (
                  <button type="button" className="btn sm" onClick={() => void editor({ open_command: f.command })}>Use</button>
                )}
              </div>
            ))}
          </div>
        </Item>
      </Card>
      <Group title="VS Code inside Orpheus">
        <Card>
          <Item
            id="editor-server"
            hit={hit}
            title={status?.installed ? "Installed" : "Not downloaded"}
            desc={status ? `code-server ${status.version}${status.custom ? ", from the path below" : status.supported ? `, about ${mb(status.size)}` : ", not available on this system"}` : undefined}
          >
            {downloading ? (
              <span className="meta mono">{progress?.phase === "download" ? `${mb(progress.done)} of ${mb(progress.total)}` : progress?.phase === "verify" ? "checking…" : progress?.phase === "extract" ? "unpacking…" : "starting…"}</span>
            ) : status?.installed && !status.custom ? (
              <>
                <button type="button" className="btn sm" onClick={() => run(api.editorInstall())}>Download again</button>
                <button type="button" className="btn sm danger" onClick={() => run(api.editorUninstall())}>Remove</button>
              </>
            ) : !status?.installed && status?.supported ? (
              <button type="button" className="btn sm white" onClick={() => run(api.editorInstall())}>Download</button>
            ) : null}
          </Item>
          <Item title="Use my own server" desc="Path to a code-server program, in place of the download." stack>
            <input
              aria-label="Server path"
              className="field mono"
              style={{ width: "100%" }}
              placeholder="/usr/bin/code-server"
              value={server}
              onChange={(e) => setServer(e.target.value)}
              onBlur={() => commit("server_path", server)}
              onKeyDown={(e) => e.key === "Enter" && e.currentTarget.blur()}
            />
          </Item>
        </Card>
        <span className="hint" style={{ fontSize: 12, color: "var(--muted)" }}>
          It runs only on this computer, one server for each task you open (up to 3 at once), with your VS Code settings and extensions kept between tasks.
        </span>
      </Group>
    </>
  );
}

function Card({ children }: { children: ReactNode }) {
  return <div className="setcard">{children}</div>;
}

function Group({ title, children }: { title: string; children: ReactNode }) {
  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 8, minWidth: 0 }}>
      <span style={{ fontWeight: 600, fontSize: 13 }}>{title}</span>
      {children}
    </div>
  );
}

/** One setting: title and description on the left, its controls on the right (or under, when `stack`). */
function Item({ id, hit, title, desc, stack, children }: { id?: string; hit?: string | null; title: string; desc?: string; stack?: boolean; children?: ReactNode }) {
  return (
    <div className="setitem">
      <div className={`setrow ${stack ? "stack" : ""}`} data-setting={id} data-hit={id && id === hit ? "" : undefined}>
        <div className="settext">
          <span style={{ fontWeight: 500 }}>{title}</span>
          {desc && <span className="hint" style={{ fontSize: 12, color: "var(--muted)" }}>{desc}</span>}
        </div>
        {children && <div className="row" style={{ flexWrap: "wrap", gap: 6 }}>{children}</div>}
      </div>
    </div>
  );
}

function Soon({ title, children }: { title: string; children: ReactNode }) {
  return (
    <Group title={title}>
      <div className="setcard soon">{children}</div>
    </Group>
  );
}

function SoonRow({ title, desc, tag }: { title: string; desc?: string; tag: string }) {
  return (
    <div className="setitem">
      <div className="row" style={{ gap: 12, opacity: 0.9 }}>
        <div style={{ display: "flex", flexDirection: "column", minWidth: 0, flex: 1 }}>
          <span style={{ color: "var(--muted)", fontWeight: 500 }}>{title}</span>
          {desc && <span className="meta" style={{ whiteSpace: "normal" }}>{desc}</span>}
        </div>
        <span className="kbd">{tag}</span>
      </div>
    </div>
  );
}

function AgentCard({ kind, settings, save, hit, prefix, note }: { kind: "claude" | "codex"; settings: Pick<Settings, "claude" | "codex">; save: Save; hit: string | null; prefix: string; note?: string }) {
  const current = settings[kind];
  const name = kind === "claude" ? "Claude Code" : "Codex";
  const catalog = useCatalog(kind);
  const levels = effortsFor(catalog, kind, current.model ?? "");
  // A saved level stays in sight even if the model doesn't list it.
  const efforts = current.effort && !levels.includes(current.effort) ? [...levels, current.effort] : levels;
  const pick = (model: string) => {
    const accepted = effortsFor(catalog, kind, model);
    const effort = current.effort && accepted.includes(current.effort) ? current.effort : null;
    void save({ [kind]: { model: model || null, effort } });
  };
  return (
    <Card>
      <div className="setitem">
        <div className="row" style={{ gap: 10 }}>
          <AgentIcon kind={kind} />
          <span style={{ fontWeight: 600 }}>{name}</span>
          <span className="meta">{note ?? "built in"}</span>
        </div>
      </div>
      <Item id={`${prefix}${kind}-model`} hit={hit} title="Model">
        <ModelChip label={`${name} model`} family={kind} value={current.model ?? ""} onPick={pick} icon wide />
      </Item>
      <Item id={`${prefix}${kind}-effort`} hit={hit} title="Effort" stack>
        {["", ...efforts].map((v) => (
          <Option key={v} on={(current.effort ?? "") === v} onClick={() => save({ [kind]: { ...current, effort: v || null } })}>{v || "default"}</Option>
        ))}
      </Item>
    </Card>
  );
}

function Limit({ id, hit, label, desc, value, min, save }: { id: string; hit: string | null; label: string; desc?: string; value: number; min: number; save: (n: number) => Promise<unknown> }) {
  const [text, setText] = useState(String(value));
  useEffect(() => setText(String(value)), [value]);
  const commit = () => {
    const n = Math.floor(Number(text));
    if (n >= min && n !== value) void save(n);
    else setText(String(value));
  };
  return (
    <Item id={id} hit={hit} title={label} desc={desc}>
      <input aria-label={label} className="field mono" style={{ width: 92 }} type="number" min={min} value={text} onChange={(e) => setText(e.target.value)} onBlur={commit} onKeyDown={(e) => e.key === "Enter" && e.currentTarget.blur()} />
    </Item>
  );
}

const PRICE_FIELDS: [keyof Price, string][] = [["input", "Input"], ["output", "Output"], ["cache_read", "Cache read"], ["cache_write", "Cache write"]];
const EMPTY = { model: "", input: "", output: "", cache_read: "", cache_write: "" };

function Prices({ custom, save, hit }: { custom: Settings["prices"]; save: Save; hit: string | null }) {
  const [builtIn, setBuiltIn] = useState<Settings["prices"]>({});
  const [draft, setDraft] = useState(EMPTY);
  useEffect(() => void api.priceTable().then(setBuiltIn).catch(() => {}), []);

  // Picking a known model starts from its list price.
  const choose = (model: string) => {
    const known = custom[model] ?? builtIn[model];
    setDraft(
      known
        ? { model, input: String(known.input), output: String(known.output), cache_read: String(known.cache_read), cache_write: String(known.cache_write) }
        : { ...draft, model },
    );
  };
  const add = (e: React.FormEvent) => {
    e.preventDefault();
    const model = draft.model.trim();
    if (!model || draft.input === "" || draft.output === "") return;
    const price = { input: Number(draft.input), output: Number(draft.output), cache_read: Number(draft.cache_read), cache_write: Number(draft.cache_write) };
    void save({ prices: { ...custom, [model]: price } }).then(() => setDraft(EMPTY));
  };
  const entries = Object.entries(custom);

  return (
    <>
      {entries.length > 0 && (
        <Group title="Your prices">
          <Card>
            {entries.map(([model, price]) => (
              <Item key={model} title={model} stack>
                <span className="meta">{PRICE_FIELDS.map(([f, name]) => `${name.toLowerCase()} $${price[f]}`).join(" · ")}</span>
                <span style={{ flex: 1 }} />
                <button
                  type="button"
                  className="btn sm ghost"
                  onClick={() => {
                    const rest = { ...custom };
                    delete rest[model];
                    void save({ prices: rest });
                  }}
                >
                  Remove
                </button>
              </Item>
            ))}
          </Card>
        </Group>
      )}
      <Group title="Set a price">
        <Card>
          <div className="setitem" data-setting="prices-custom" data-hit={hit === "prices-custom" ? "" : undefined}>
            <form style={{ display: "flex", flexDirection: "column", gap: 10 }} onSubmit={add}>
              <div className="row" style={{ flexWrap: "wrap", gap: 8, alignItems: "flex-end" }}>
                <label className="pricefield" style={{ flex: "1 1 220px" }}>
                  <span className="hint">Model</span>
                  <input className="field mono" list="price-models" placeholder="model" value={draft.model} onChange={(e) => choose(e.target.value)} />
                </label>
                <datalist id="price-models">
                  {Object.keys(builtIn).map((m) => <option key={m} value={m} />)}
                </datalist>
                {PRICE_FIELDS.map(([field, name]) => (
                  <label key={field} className="pricefield" style={{ width: 112 }}>
                    <span className="hint">{name}</span>
                    <input className="field mono" type="number" min="0" step="any" value={draft[field]} onChange={(e) => setDraft({ ...draft, [field]: e.target.value })} />
                  </label>
                ))}
              </div>
              <div className="row">
                <span className="hint" style={{ flex: 1 }}>A known model starts from its list price. You can also type a name.</span>
                <button type="submit" className="btn sm">Set price</button>
              </div>
            </form>
          </div>
        </Card>
      </Group>
    </>
  );
}

function Shortcut({ action, label, custom, save, hit }: { action: Action; label: string; custom: Settings["shortcuts"]; save: Save; hit: string | null }) {
  const [recording, setRecording] = useState(false);
  const [problem, setProblem] = useState("");
  const combos = bindings(custom);

  const record = (e: React.KeyboardEvent) => {
    if (!recording) return;
    if (e.key === "Tab") return setRecording(false);
    e.preventDefault();
    e.stopPropagation();
    if (e.key === "Escape") return (setRecording(false), setProblem(""));
    const combo = comboOf(e);
    if (!combo) {
      if (!["Control", "Alt", "Shift", "Meta"].includes(e.key)) setProblem("Use Ctrl, Alt or an F key.");
      return;
    }
    const taken = ACTIONS.find((a) => a.id !== action && combos[a.id] === combo);
    if (taken) return setProblem(`Already used by “${taken.label}”.`);
    setRecording(false);
    setProblem("");
    void save({ shortcuts: { ...custom, [action]: combo } });
  };

  const reset = () => {
    const rest = { ...custom };
    delete rest[action];
    void save({ shortcuts: rest });
  };

  return (
    <Item id={`shortcut-${action}`} hit={hit} title={label} desc={problem || undefined}>
      {custom[action] && <button type="button" className="btn sm ghost" onClick={reset}>Reset</button>}
      <button
        type="button"
        className={`opt mono ${recording ? "on" : ""}`}
        data-recording={recording ? "" : undefined}
        onClick={() => setRecording(true)}
        onBlur={() => (setRecording(false), setProblem(""))}
        onKeyDown={record}
      >
        {recording ? "press keys…" : combos[action]}
      </button>
    </Item>
  );
}

function Option({ on, onClick, children }: { on: boolean; onClick: () => void; children: ReactNode }) {
  return <button type="button" className={`opt ${on ? "on" : ""}`} aria-pressed={on} onClick={onClick}>{children}</button>;
}

function Toggle({ on, onClick, label }: { on: boolean; onClick: () => void; label: string }) {
  return (
    <button type="button" className={`opt ${on ? "on" : ""}`} role="switch" aria-checked={on} aria-label={label} onClick={onClick}>
      <span className="sw" aria-hidden />{on ? "On" : "Off"}
    </button>
  );
}
