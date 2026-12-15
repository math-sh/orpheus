import { useState } from "react";
import { api, type Bot } from "../lib/ipc";
import { useApp } from "../store/app";
import { EFFORTS } from "../store/board";
import { AvatarImage, GALLERY } from "./Sprite";
import { AgentIcon } from "./AgentIcon";
import { ModelChip } from "./ModelPicker";
import { CloseButton, Dialog } from "./ui";

const AGENTS = [
  { id: "claude", label: "Claude", hint: "Claude Code, from Anthropic" },
  { id: "codex", label: "Codex", hint: "Codex CLI, from OpenAI" },
] as const;
const VALID = /^[A-Za-z0-9_][A-Za-z0-9_-]{0,39}$/;

export function BotForm(props: { bot?: Bot; onClose: () => void; onSaved: (name: string) => void; onDelete: () => void }) {
  const { bot } = props;
  const bots = useApp((s) => s.bots);
  const { fail, toast, reloadBots } = useApp.getState();
  const [name, setName] = useState(bot?.name ?? "");
  const [role, setRole] = useState(bot?.role ?? "");
  const [agent, setAgent] = useState<"claude" | "codex">(bot?.agent === "codex" ? "codex" : "claude");
  const [model, setModel] = useState(bot?.model ?? "");
  const [effort, setEffort] = useState(bot?.effort ?? "");
  const [avatar, setAvatar] = useState(bot?.avatar && GALLERY.includes(bot.avatar) ? bot.avatar : GALLERY[0]);
  const problem = !name
    ? ""
    : !VALID.test(name)
      ? "Use unaccented letters, numbers, - and _, not starting with -."
      : !bot && bots.some((b) => b.name === name)
        ? "A bot with this name already exists."
        : "";
  const ready = !!name && !problem;

  /** Each agent has its own models and efforts, so switching starts over from the defaults. */
  const pickAgent = (next: "claude" | "codex") => {
    if (next === agent) return;
    setAgent(next);
    setModel("");
    if (!EFFORTS[next].includes(effort)) setEffort("");
  };

  const save = () => {
    if (!ready) return;
    const spec = { name, role, agent, model: model || null, effort: EFFORTS[agent].includes(effort) ? effort : null, avatar };
    api
      .saveBot(spec, !bot)
      .then(reloadBots)
      .then(() => (toast({ text: `Bot ${name} saved.` }), props.onSaved(name)))
      .catch((e) => fail(e, "The bot was not saved"));
  };

  return (
    <Dialog label={bot ? "Configure bot" : "New bot"} width={720} top={64} onClose={props.onClose} onConfirm={save}>
      <div className="bhead">
        <span className="bavatar">
          <AvatarImage name={avatar} size={48} />
        </span>
        <div style={{ minWidth: 0, flex: 1 }}>
          <span className="hint">{bot ? "Configure bot" : "New bot"}</span>
          <h2 className="ell">bot:{name || "name"}</h2>
          <span className="muted ell" style={{ fontSize: 13, display: "block" }}>{role || "No role yet. It is shown in the bot list."}</span>
        </div>
        <CloseButton onClick={props.onClose} />
      </div>
      <div className="dbody" style={{ gap: 24, padding: 24 }}>
        <div className="bgrid">
          <Field label="Name">
            <span className={`bname ${problem ? "bad" : ""}`}>
              <span className="mono muted">bot:</span>
              <input value={name} placeholder="lume" readOnly={!!bot} autoFocus={!bot} aria-label="Name" onChange={(e) => setName(e.target.value)} />
            </span>
            {problem ? <span className="err">{problem}</span> : <span className="hint">{bot ? "The name is its address and cannot change." : "Its address. Letters, numbers, - and _."}</span>}
          </Field>
          <Field label="Role">
            <input className="field" value={role} maxLength={80} placeholder="In one line: what this bot does" onChange={(e) => setRole(e.target.value)} />
            <span className="hint">Shown in the bot list{bot ? "" : " and opens SOUL.md"}.</span>
          </Field>
        </div>
        <Field label="Avatar">
          <div className="bavatars">
            {GALLERY.map((g) => (
              <button key={g} aria-label={g} aria-pressed={avatar === g} className={`av ${avatar === g ? "on" : ""}`} onClick={() => setAvatar(g)}>
                <AvatarImage name={g} size={48} />
              </button>
            ))}
          </div>
        </Field>
        <Field label="Agent">
          <div className="bagents">
            {AGENTS.map((a) => (
              <button key={a.id} type="button" aria-pressed={agent === a.id} className={`bagent ${agent === a.id ? "on" : ""}`} onClick={() => pickAgent(a.id)}>
                <span className="ic">
                  <AgentIcon kind={a.id} size={20} />
                </span>
                <span style={{ flex: 1, minWidth: 0 }}>
                  <b>{a.label}</b>
                  <span className="hint" style={{ display: "block" }}>{a.hint}</span>
                </span>
                <span className="radio" />
              </button>
            ))}
          </div>
        </Field>
        <div className="bgrid">
          <Field label="Model">
            <ModelChip label="Model" family={agent} value={model} onPick={setModel} icon full />
            <span className="hint">The same list as in Settings and New task.</span>
          </Field>
          <Field label="Effort">
            <div className="seg" role="group" aria-label="Effort">
              {["", ...EFFORTS[agent]].map((v) => (
                <button key={v} type="button" aria-pressed={effort === v} className={effort === v ? "on" : ""} onClick={() => setEffort(v)}>{v || "default"}</button>
              ))}
            </div>
            <span className="hint">How hard it thinks before answering.</span>
          </Field>
        </div>
      </div>
      <div className="dfoot">
        {bot ? (
          <button className="btn danger" style={{ marginRight: "auto" }} onClick={props.onDelete}>Delete bot</button>
        ) : (
          <span className="hint" style={{ marginRight: "auto" }}>Creates a folder with SOUL.md in ~/.orpheus/bots</span>
        )}
        <button className="btn ghost" onClick={props.onClose}>Cancel</button>
        <button className="btn white" disabled={!ready} onClick={save}>
          {bot ? "Save" : "Create bot"}<span className="kbd">Ctrl Enter</span>
        </button>
      </div>
    </Dialog>
  );
}

export function DeleteBot({ bot, onClose }: { bot: Bot; onClose: () => void }) {
  const { fail, toast, reloadBots } = useApp.getState();
  const running = useApp((s) => Object.values(s.agents).filter((a) => a.bot === bot.name && a.state !== "exited").length);
  const remove = () =>
    api
      .removeBot(bot.name)
      .then(reloadBots)
      .then(() => (toast({ text: `Bot ${bot.name} deleted.` }), onClose()))
      .catch((e) => fail(e, "The bot was not deleted"));
  return (
    <Dialog label="Delete bot" width={460} top={200} onClose={onClose}>
      <div className="dhead">
        <div style={{ minWidth: 0, flex: 1 }}>
          <h2>Delete bot {bot.name}?</h2>
          <span className="muted" style={{ fontSize: 13 }}>Its folder moves to ~/.orpheus/deleted-bots.</span>
        </div>
        <CloseButton onClick={onClose} />
      </div>
      <div className="dbody">
        <div className="files">{bot.dir}</div>
        <span className="muted" style={{ fontSize: 13 }}>
          The tasks, branches and worktrees it created stay where they are.
          {running > 0 && ` ${running} agent(s) from this bot keep running until they finish.`}
        </span>
      </div>
      <div className="dfoot">
        <button className="btn ghost" onClick={onClose}>Cancel</button>
        <button className="btn danger solid" onClick={remove}>Delete {bot.name}</button>
      </div>
    </Dialog>
  );
}

function Field({ label, children }: { label: string; children: React.ReactNode }) {
  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
      <span className="lbl">{label}</span>
      {children}
    </div>
  );
}
