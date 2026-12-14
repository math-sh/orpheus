import { open as pickFiles } from "@tauri-apps/plugin-dialog";
import { ArrowLeft, ChevronDown, ChevronRight, Paperclip, Square, X } from "lucide-react";
import { type KeyboardEvent, memo, type ReactNode, type RefObject, useEffect, useLayoutEffect, useRef, useState } from "react";
import { Markdown } from "../components/Markdown";
import { AgentQuestion } from "../components/QuestionActions";
import { Filo } from "../components/Sprite";
import { type Agent, api, type ChatSubagent } from "../lib/ipc";
import { useChat } from "../lib/useChat";
import { takePastedImages, useDroppedPaths } from "../lib/useFileDrop";
import { useApp } from "../store/app";
import { baseName, canResume, limitNote } from "../store/board";
import { composed, duration, EMPTY_BOX, type Item, relative, settle, userCount, verb } from "../store/chat";

/** Lines drawn at once: a long conversation shows its end. */
const PAGE = 200;

let nextPending = 1;

export function ChatView({ agent, now, covered, drops, keys, field, footer, screen, onTerminal, onDiff }: {
  agent: Agent;
  now: number;
  /** The sidebar hides it: nothing is read. */
  covered: boolean;
  /** Takes dropped files. */
  drops: boolean;
  /** Answers a question by number. */
  keys: boolean;
  /** The composer's text area. */
  field: RefObject<HTMLTextAreaElement | null>;
  /** Shown above the composer. */
  footer: ReactNode;
  /** The last lines of the terminal. */
  screen: () => string;
  onTerminal: () => void;
  onDiff: () => void;
}) {
  const id = agent.id;
  const who = agent.bot ?? agent.kind;
  const editChat = useApp((s) => s.editChat);
  const fail = useApp((s) => s.fail);
  const usage = useApp((s) => s.usage);
  const { draft, files, pending } = useApp((s) => s.chats[id] ?? EMPTY_BOX);
  // Another session: what was sent to the old one will not show up.
  const chat = useChat(id, null, !covered, () => editChat(id, () => ({ pending: [] })));
  const [open, setOpen] = useState<{ sub: ChatSubagent; description: string } | null>(null);
  const [sending, setSending] = useState(false);

  const waiting = settle(pending, chat.items);
  useEffect(() => {
    if (waiting !== pending) editChat(id, (box) => ({ pending: settle(box.pending, chat.items) }));
  }, [waiting, pending, chat.items, editChat, id]);

  const exited = agent.state === "exited";
  const working = agent.state === "working";
  const question = exited ? null : agent.question;
  const blocked = !exited && !question && (agent.state === "needs_you" || !!agent.setup);
  const starting = agent.state === "starting";
  const limit = limitNote(agent, usage, now);
  const disabled = blocked || starting || (exited && !canResume(agent));

  const attach = (paths: string[]) => {
    editChat(id, (box) => ({ files: [...new Set([...box.files, ...paths])] }));
    field.current?.focus();
  };
  const composing = !open;
  const over = useDroppedPaths(attach, drops && composing);
  const choose = async () => {
    const picked = await pickFiles({ multiple: true });
    if (picked?.length) attach(picked);
  };

  const message = composed(draft, files);
  const send = () => {
    // Before the first reading there is nothing to tell the message apart by.
    if (!message || disabled || sending || !chat.loaded) return;
    setSending(true);
    const after = userCount(chat.items);
    // An answer to a question never shows as a message of its own.
    const answering = !!question;
    api
      .instruct(id, message)
      .then(() =>
        editChat(id, (box) => ({
          draft: box.draft === draft ? "" : box.draft,
          files: box.files.filter((f) => !files.includes(f)),
          pending: answering ? box.pending : [...box.pending, { id: nextPending++, text: message, after }],
        })),
      )
      .catch((e) => fail(e, "The message was not sent"))
      .finally(() => setSending(false));
  };
  const stop = () => void api.pause(id).catch((e) => fail(e));
  const onKey = (e: KeyboardEvent<HTMLTextAreaElement>) => {
    if (e.nativeEvent.isComposing) return;
    if (e.key === "Enter" && !e.shiftKey) send();
    else if (e.key === "Escape" && working) stop();
    else return;
    e.preventDefault();
  };

  useEffect(() => {
    if (!disabled && composing && !covered) field.current?.focus();
  }, [disabled, composing, covered, field]);

  const running = working ? [...chat.items].reverse().find((i) => i.type === "tool" && !i.result) : undefined;

  return (
    <div className="chat">
      {open ? (
        <Subagent key={open.sub.agent} agent={agent} sub={chat.subagents.find((s) => s.agent === open.sub.agent) ?? open.sub} description={open.description} covered={covered} onBack={() => setOpen(null)} />
      ) : (
        <Scroll follow={[chat.items, waiting.length, question?.id, blocked, limit, working]}>
          {chat.error ? (
            <div className="chat-note">
              <span className="err">Could not read the conversation.</span>
              <span className="meta">{chat.error}</span>
              <div className="row">
                <button className="btn sm" onClick={chat.retry}>Retry</button>
                <button className="btn sm" onClick={onTerminal}>Open Terminal</button>
              </div>
            </div>
          ) : !chat.loaded ? (
            <p className="meta">loading…</p>
          ) : (
            chat.items.length === 0 && !blocked && (
              <div style={{ display: "flex", flexDirection: "column", alignItems: "center", gap: 8, padding: 32, textAlign: "center" }}>
                <Filo pose="idle" scale={2} />
                <span>Nothing said yet.</span>
                <span className="meta">Messages show up as {who} writes them to its transcript.</span>
              </div>
            )
          )}
          <Items items={chat.items} subagents={chat.subagents} cwd={agent.cwd} live={working || agent.state === "needs_you"} onDiff={onDiff} onOpen={(sub, description) => setOpen({ sub, description })} />
          {(working || starting) && (
            <div className="row" role="status">
              <span className="dot working" />
              <span style={{ fontSize: 13 }}>{starting ? "Starting…" : "Working"}</span>
              {running?.type === "tool" && <span className="meta ell">{relative(running.summary, agent.cwd)}</span>}
            </div>
          )}
          {agent.state === "done" && (agent.added > 0 || agent.removed > 0) && (
            <div className="chat-note" style={{ flexDirection: "row", alignItems: "center" }}>
              <span className="mono" style={{ fontSize: 12 }}>
                <span style={{ color: "var(--done)" }}>+{agent.added}</span> <span style={{ color: "var(--del)" }}>−{agent.removed}</span>
              </span>
              <span className="meta">in this task</span>
              <button className="btn sm" style={{ marginLeft: "auto" }} onClick={onDiff}>View diff</button>
            </div>
          )}
          {question && <AgentQuestion key={question.id} agent={agent} keys={keys && composing} />}
          {limit && !exited && (
            <Turn title={limit}>
              <span>The session stays open; send a message after the reset.</span>
              <div className="row">
                <button className="btn sm" onClick={onTerminal}>Open Terminal</button>
              </div>
            </Turn>
          )}
          {blocked && <Waiting who={who} setup={!!agent.setup} screen={screen} onTerminal={onTerminal} />}
        </Scroll>
      )}
      {footer}
      {composing && (
        <div className="chat-foot">
          {waiting.map((p) => (
            <div key={p.id} className="pending">
              <span className="meta">{working ? "queued" : "sent"}</span>
              <span className="ell" title={p.text}>{p.text}</span>
              <button className="btn sm ghost" style={{ marginLeft: "auto", padding: "0 6px" }} aria-label="Dismiss" title="Stop waiting for it here" onClick={() => editChat(id, (box) => ({ pending: box.pending.filter((q) => q.id !== p.id) }))}>
                <X size={13} />
              </button>
            </div>
          ))}
          <div className={`chatbox ${over ? "dropping" : ""}`}>
            {files.length > 0 && (
              <div className="row" style={{ flexWrap: "wrap", gap: 6 }}>
                {files.map((f) => (
                  <button key={f} className="btn sm" title={`${f} · remove`} onClick={() => editChat(id, (box) => ({ files: box.files.filter((x) => x !== f) }))}>
                    {baseName(f)}
                    <X size={12} />
                  </button>
                ))}
              </div>
            )}
            <textarea
              ref={field}
              aria-label="Message"
              rows={2}
              value={draft}
              disabled={blocked || (exited && !canResume(agent))}
              placeholder={
                blocked ? "Answer in Terminal first"
                : question?.kind === "permission" ? `A message now denies the request and tells ${who} why…`
                : question ? "A message is sent as your answer…"
                : exited ? (canResume(agent) ? `Message ${who}… (resumes the conversation)` : "There is no saved conversation to resume")
                : `Message ${who}…`
              }
              onChange={(e) => editChat(id, () => ({ draft: e.target.value }))}
              onKeyDown={onKey}
              onPaste={(e) => void takePastedImages(e, attach)}
            />
            <div className="row">
              <button className="btn sm ghost" style={{ padding: "0 6px" }} aria-label="Attach files" title="Attach files" onClick={() => void choose().catch((e) => fail(e))}>
                <Paperclip size={15} />
              </button>
              <span className="meta ell">{over ? "drop to attach" : "Shift Enter new line · drop or paste files"}</span>
              <span style={{ marginLeft: "auto" }} />
              {working && (
                <button className="btn sm" onClick={stop}>
                  <Square size={12} />Stop<span className="kbd">Esc</span>
                </button>
              )}
              <button className="btn sm white" disabled={!message || disabled || sending || !chat.loaded} onClick={send}>
                {working ? "Queue" : "Send"}<span className="kbd">Enter</span>
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}

/** Stays at the end while what follows changes, unless the user scrolled up. */
function Scroll({ follow, children }: { follow: unknown[]; children: ReactNode }) {
  const box = useRef<HTMLDivElement>(null);
  const atEnd = useRef(true);
  useLayoutEffect(() => {
    if (atEnd.current) box.current!.scrollTop = box.current!.scrollHeight;
  }, follow);
  return (
    <div
      ref={box}
      className="chat-scroll"
      onScroll={(e) => {
        const el = e.currentTarget;
        atEnd.current = el.scrollHeight - el.scrollTop - el.clientHeight < 40;
      }}
    >
      <div className="chat-col">{children}</div>
    </div>
  );
}

type OpenSubagent = (sub: ChatSubagent, description: string) => void;

function Items({ items, subagents, cwd, live, onDiff, onOpen }: {
  items: Item[];
  subagents: ChatSubagent[];
  cwd: string;
  /** A call with no result is still running. */
  live: boolean;
  onDiff: () => void;
  onOpen: OpenSubagent;
}) {
  const [shown, setShown] = useState(PAGE);
  const from = Math.max(0, items.length - shown);
  // Calls in a row sit closer than the messages around them.
  const groups: Item[][] = [];
  for (const item of items.slice(from)) {
    const call = item.type === "tool" || item.type === "subagent";
    const last = groups[groups.length - 1];
    if (call && last && (last[0].type === "tool" || last[0].type === "subagent")) last.push(item);
    else groups.push([item]);
  }
  return (
    <>
      {from > 0 && (
        <button className="btn sm ghost" style={{ alignSelf: "center" }} onClick={() => setShown(shown + PAGE)}>
          Show earlier messages
        </button>
      )}
      {groups.map((group) => {
        const [first] = group;
        if (first.type === "user") return <div key={first.id} className="said">{first.text}</div>;
        if (first.type === "agent") return <Markdown key={first.id} text={first.text} />;
        return (
          <div key={first.id} style={{ display: "flex", flexDirection: "column", gap: 2 }}>
            {group.map((item) => {
              if (item.type === "tool") return <Tool key={item.id} item={item} cwd={cwd} live={live} onDiff={onDiff} />;
              if (item.type !== "subagent") return null;
              const sub = subagents.find((s) => s.id === item.id);
              const done = sub?.finished || !!item.result;
              return (
                <button key={item.id} className="subrow" disabled={!sub} onClick={() => sub && onOpen(sub, item.description)}>
                  <span className={`dot ${done ? "done" : live ? "working" : "idle"}`} />
                  <span className="muted">Subagent</span>
                  <span className="ell">{item.description}</span>
                  {sub && <span className="meta" style={{ marginLeft: "auto", whiteSpace: "nowrap" }}>{sub.tools} tools · {duration(sub.seconds)}</span>}
                  {sub && <ChevronRight size={14} />}
                </button>
              );
            })}
          </div>
        );
      })}
    </>
  );
}

const Tool = memo(
  function Tool({ item, cwd, live, onDiff }: { item: Extract<Item, { type: "tool" }>; cwd: string; live: boolean; onDiff: () => void }) {
    const [open, setOpen] = useState(false);
    const result = item.result;
    // Only files of the task show in its diff.
    const inTask = !!item.file && relative(item.file, cwd) !== item.file;
    const summary = relative(item.file ?? item.summary, cwd);
    return (
      <div>
        <div className="toolrow">
          <button aria-expanded={open} disabled={!result?.output} onClick={() => setOpen(!open)}>
            {open ? <ChevronDown size={13} /> : <ChevronRight size={13} />}
            <span style={{ color: "var(--text)", fontWeight: 500, flex: "none" }}>{verb(item.name)}</span>
            <span className="mono ell" style={{ fontSize: 12 }}>{summary}</span>
            <span style={{ marginLeft: "auto" }} />
            {!result ? (
              live ? <span className="dot working" /> : <span className="meta">no result</span>
            ) : !result.ok ? (
              <span className="err">{result.note ?? "failed"}</span>
            ) : item.file ? (
              <span className="mono" style={{ fontSize: 12, whiteSpace: "nowrap" }}>
                <span style={{ color: "var(--done)" }}>+{result.added}</span> <span style={{ color: "var(--del)" }}>−{result.removed}</span>
              </span>
            ) : (
              result.note && <span className="meta" style={{ whiteSpace: "nowrap" }}>{result.note}</span>
            )}
          </button>
          {inTask && result?.ok && (
            <button className="mdlink" style={{ flex: "none", fontSize: 12 }} onClick={onDiff}>View diff</button>
          )}
        </div>
        {open && result && <pre className="cmd toolout">{result.output}</pre>}
      </div>
    );
  },
  // `onDiff` is made anew each render and always does the same.
  (a, b) => a.item === b.item && a.cwd === b.cwd && a.live === b.live,
);

function Subagent({ agent, sub, description, covered, onBack }: { agent: Agent; sub: ChatSubagent; description: string; covered: boolean; onBack: () => void }) {
  const chat = useChat(agent.id, sub.agent, !covered);
  return (
    <Scroll follow={[chat.items]}>
      <div className="row">
        <button className="btn sm ghost" onClick={onBack}>
          <ArrowLeft size={14} />Back to {agent.bot ?? agent.kind}
        </button>
        <span className="meta" style={{ marginLeft: "auto" }}>{sub.tools} tools · {duration(sub.seconds)}</span>
      </div>
      <strong style={{ fontWeight: 600 }}>{description}</strong>
      {chat.error && <span className="err">{chat.error}</span>}
      <Items items={chat.items} subagents={chat.subagents} cwd={agent.cwd} live={!sub.finished} onDiff={() => {}} onOpen={() => {}} />
    </Scroll>
  );
}

function Turn({ title, children }: { title: string; children: ReactNode }) {
  return (
    <div className="askbox">
      <span className="row" style={{ color: "var(--turn)", fontWeight: 600, fontSize: 13 }}>
        <span className="dot turn" />
        {title}
      </span>
      {children}
    </div>
  );
}

/** What the chat can't show: a login, folder trust, a plan or a menu. */
function Waiting({ who, setup, screen, onTerminal }: { who: string; setup: boolean; screen: () => string; onTerminal: () => void }) {
  const [tail, setTail] = useState("");
  const read = useRef(screen);
  read.current = screen;
  useEffect(() => {
    const update = () => setTail(read.current());
    update();
    const timer = setInterval(update, 700);
    return () => clearInterval(timer);
  }, []);
  return (
    <Turn title={setup ? "The project's setup is in the terminal" : `${who} is waiting in the terminal`}>
      <span>
        {setup
          ? "It runs before the agent starts. If it failed, retry or skip it there."
          : "It shows something the chat cannot: a login, folder trust, a plan to approve or a menu. What you wrote is kept and nothing is sent from here until you answer."}
      </span>
      {tail && <pre className="cmd">{tail}</pre>}
      <div className="row">
        <button className="btn sm white" onClick={onTerminal}>Continue in Terminal</button>
      </div>
    </Turn>
  );
}
