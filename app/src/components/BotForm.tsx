import { useState } from "react";
import { api, type Bot } from "../lib/ipc";
import { useApp } from "../store/app";
import { AvatarImage, GALLERY } from "./Sprite";
import { CloseButton, Dialog } from "./ui";

const EFFORTS = { claude: ["low", "medium", "high", "xhigh", "max"], codex: ["low", "medium", "high", "xhigh"] };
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
      ? "Use letras sem acento, números, - e _, sem começar com -."
      : !bot && bots.some((b) => b.name === name)
        ? "Já existe um bot com esse nome."
        : "";
  const ready = !!name && !problem;

  const save = () => {
    if (!ready) return;
    const spec = { name, role, agent, model: model || null, effort: EFFORTS[agent].includes(effort) ? effort : null, avatar };
    api
      .saveBot(spec, !bot)
      .then(reloadBots)
      .then(() => (toast({ text: `Bot ${name} salvo.` }), props.onSaved(name)))
      .catch((e) => fail(e, "O bot não foi salvo"));
  };

  return (
    <Dialog label={bot ? "Configurar bot" : "Novo bot"} width={680} top={64} onClose={props.onClose} onConfirm={save}>
      <div className="dhead">
        <AvatarImage name={avatar} size={48} />
        <div style={{ minWidth: 0, flex: 1 }}>
          <h2>{bot ? `Configurar ${bot.name}` : "Novo bot"}</h2>
          <span className="muted" style={{ fontSize: 13 }}>O nome é o endereço dele: bot:{name || "nome"}</span>
        </div>
        <CloseButton onClick={props.onClose} />
      </div>
      <div className="dbody" style={{ gap: 16, paddingTop: 18 }}>
        <div style={{ display: "grid", gridTemplateColumns: "240px minmax(0,1fr)", gap: 12, alignItems: "start" }}>
          <Field label="Nome">
            <input className={`field mono ${problem ? "bad" : ""}`} value={name} placeholder="ex.: lume" readOnly={!!bot} autoFocus={!bot} onChange={(e) => setName(e.target.value)} />
            {problem && <span className="err">{problem}</span>}
          </Field>
          <Field label="Papel">
            <input className="field" value={role} maxLength={80} placeholder="Em uma linha: o que este bot faz" onChange={(e) => setRole(e.target.value)} />
            <span className="hint">Aparece na lista de bots{bot ? "" : " e abre o SOUL.md"}.</span>
          </Field>
        </div>
        <Field label="Agente">
          <div className="row">
            {(["claude", "codex"] as const).map((a) => (
              <button key={a} className={`opt ${agent === a ? "on" : ""}`} onClick={() => setAgent(a)}>{a === "claude" ? "Claude" : "Codex"}</button>
            ))}
          </div>
        </Field>
        <div style={{ display: "grid", gridTemplateColumns: "240px minmax(0,1fr)", gap: 12, alignItems: "start" }}>
          <Field label="Modelo">
            <input className="field mono" value={model} placeholder="padrão do agente" onChange={(e) => setModel(e.target.value)} />
          </Field>
          <Field label="Esforço">
            <div className="row" style={{ flexWrap: "wrap", gap: 6 }}>
              {["", ...EFFORTS[agent]].map((v) => (
                <button key={v} className={`opt ${effort === v ? "on" : ""}`} onClick={() => setEffort(v)}>{v || "padrão"}</button>
              ))}
            </div>
          </Field>
        </div>
        <Field label="Avatar">
          <div className="row" style={{ flexWrap: "wrap" }}>
            {GALLERY.map((g) => (
              <button key={g} aria-label={g} aria-pressed={avatar === g} className={`av ${avatar === g ? "on" : ""}`} onClick={() => setAvatar(g)}>
                <AvatarImage name={g} size={48} />
              </button>
            ))}
          </div>
        </Field>
      </div>
      <div className="dfoot">
        {bot && <button className="btn danger" style={{ marginRight: "auto" }} onClick={props.onDelete}>Excluir bot</button>}
        <button className="btn ghost" onClick={props.onClose}>Cancelar</button>
        <button className="btn white" disabled={!ready} onClick={save}>
          {bot ? "Salvar" : "Criar bot"}<span className="kbd">Ctrl Enter</span>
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
      .then(() => (toast({ text: `Bot ${bot.name} excluído.` }), onClose()))
      .catch((e) => fail(e, "O bot não foi excluído"));
  return (
    <Dialog label="Excluir bot" width={460} top={200} onClose={onClose}>
      <div className="dhead">
        <div style={{ minWidth: 0, flex: 1 }}>
          <h2>Excluir o bot {bot.name}?</h2>
          <span className="muted" style={{ fontSize: 13 }}>A pasta vai para ~/.orpheus/bots-excluidos.</span>
        </div>
        <CloseButton onClick={onClose} />
      </div>
      <div className="dbody">
        <div className="files">{bot.dir}</div>
        <span className="muted" style={{ fontSize: 13 }}>
          As tarefas, branches e worktrees criados por ele continuam no lugar.
          {running > 0 && ` ${running} agente(s) deste bot seguem rodando até terminar.`}
        </span>
      </div>
      <div className="dfoot">
        <button className="btn ghost" onClick={onClose}>Cancelar</button>
        <button className="btn danger solid" onClick={remove}>Excluir {bot.name}</button>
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
