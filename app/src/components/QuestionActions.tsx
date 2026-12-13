import { useLayoutEffect, useRef, useState } from "react";
import { type Agent, type Answer, api } from "../lib/ipc";
import { useApp } from "../store/app";

export function useAnswer(agent: Agent) {
  const toast = useApp((s) => s.toast);
  const fail = useApp((s) => s.fail);
  return (answer: Omit<Answer, "question_id">) => {
    if (!agent.question) return;
    api
      .answer(agent.id, { ...answer, question_id: agent.question.id })
      .then(() => toast({ text: `Resposta enviada para ${agent.bot ?? agent.kind}.` }))
      .catch((e) => fail(e, "A resposta não foi enviada"));
  };
}

/** Pergunta dentro do card. Só oferece responder se o texto couber inteiro. */
export function CardQuestion({ agent, onOpen }: { agent: Agent; onOpen: () => void }) {
  const q = agent.question!;
  const answer = useAnswer(agent);
  const body = useRef<HTMLPreElement>(null);
  const [fits, setFits] = useState(false);

  useLayoutEffect(() => {
    const el = body.current!;
    const measure = () => {
      el.classList.remove("cut");
      const ok = q.complete && el.scrollHeight <= 74;
      el.classList.toggle("cut", !ok);
      setFits(ok);
    };
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(el);
    return () => observer.disconnect();
  }, [q.id, q.complete]);

  return (
    <div className="q">
      <span>{q.text}</span>
      <pre ref={body} className="cmd" hidden={!q.detail}>{q.detail}</pre>
      {q.kind === "choice" && fits && (
        <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
          {q.options.map((option, i) => (
            <button key={i} className="btn choice" onClick={() => answer({ choice: i })}>
              {option}
            </button>
          ))}
        </div>
      )}
      <div className="row" style={{ flexWrap: "wrap", gap: 6 }}>
        {q.kind === "permission" && fits && (
          <>
            <button className="btn sm turn" onClick={() => answer({ allow: true })}>Permitir</button>
            <button className="btn sm" onClick={() => answer({ allow: false })}>Negar</button>
          </>
        )}
        <button className="btn sm ghost" style={{ marginLeft: "auto" }} onClick={onOpen}>Abrir</button>
      </div>
    </div>
  );
}

/** Pergunta na tela do agente: comando inteiro e teclas 1 a 9. */
export function AgentQuestion({ agent }: { agent: Agent }) {
  const q = agent.question!;
  const answer = useAnswer(agent);
  const options =
    q.kind === "choice"
      ? q.options.map((label, i) => ({ label, run: () => answer({ choice: i }) }))
      : [
          ...(q.complete ? [{ label: "Permitir", run: () => answer({ allow: true }) }] : []),
          { label: "Negar", run: () => answer({ allow: false }) },
        ];

  const latest = useRef(options);
  latest.current = options;
  useLayoutEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement;
      // Digitando (inclusive no terminal) o número é texto, não resposta.
      if (/^(INPUT|TEXTAREA)$/.test(target.tagName) || e.ctrlKey || e.altKey || e.metaKey) return;
      if (useApp.getState().modal) return;
      latest.current[Number(e.key) - 1]?.run();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  return (
    <div className="askbox">
      <span className="row" style={{ color: "var(--turn)", fontWeight: 600, fontSize: 13 }}>
        <span className="dot turn" />
        {agent.bot ?? agent.kind} pergunta
      </span>
      <span style={{ fontSize: 15, lineHeight: 1.5 }}>{q.text}</span>
      {q.detail && <pre className="cmd">{q.detail}</pre>}
      {!q.complete && <span className="err">Comando grande demais: confira e permita pelo terminal.</span>}
      <div className="row" style={{ gap: 8, flexWrap: "wrap" }}>
        {options.map((o, i) => (
          <button key={i} className={`btn ${i === 0 && q.kind === "permission" && q.complete ? "turn" : ""}`} onClick={o.run}>
            <span className="kbd">{i + 1}</span>
            {o.label}
          </button>
        ))}
      </div>
    </div>
  );
}
