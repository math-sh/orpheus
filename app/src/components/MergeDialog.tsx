import { Check } from "lucide-react";
import { useEffect, useState } from "react";
import { type Agent, api, type MergeMethod, type MergePlan } from "../lib/ipc";
import { useApp } from "../store/app";
import { CloseButton, Dialog } from "./ui";

const BLOCKERS: Record<NonNullable<MergePlan["blocker"]>, string> = {
  dirty: "O worktree tem mudanças sem commit.",
  unpushed: "A branch tem commits que o PR ainda não recebeu. Faça o push antes.",
  not_on_base: "A branch base não está ativa na pasta do projeto.",
  base_dirty: "A pasta do projeto tem mudanças sem commit.",
  empty: "Não há nenhum commit novo para mergear.",
};

const METHODS: [MergeMethod, string][] = [["squash", "Squash"], ["merge", "Commit de merge"], ["rebase", "Rebase"]];

export function MergeDialog({ agent, onClose }: { agent: Agent; onClose: () => void }) {
  const { toast, fail, open } = useApp.getState();
  const [plan, setPlan] = useState<MergePlan>();
  const [error, setError] = useState("");
  const [method, setMethod] = useState<MergeMethod>("squash");
  const [cleanup, setCleanup] = useState(true);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    api.mergePlan(agent.id).then(setPlan).catch((e) => setError(String(e)));
  }, [agent.id]);

  const ask = (instruction: string) =>
    api
      .instruct(agent.id, instruction)
      .then(() => (toast({ text: "Instrução enviada ao agente." }), onClose()))
      .catch((e) => fail(e, "A instrução não foi enviada"));

  const run = async () => {
    if (!plan || plan.blocker || busy) return;
    setBusy(true);
    setError("");
    try {
      await api.merge(agent.id, plan.pr, plan.head, method);
    } catch (e) {
      setError(String(e));
      setBusy(false);
      return;
    }
    onClose();
    toast({ text: plan.pr ? `PR #${plan.pr} mergeado em ${plan.base}.` : `${plan.branch} mergeada em ${plan.base}.` });
    if (cleanup) {
      // O worktree só sai se estiver limpo.
      await api.archive(agent.id, true).then(() => open({ name: "board" })).catch((e) => fail(e, "O merge foi feito, mas o worktree ficou"));
    }
  };

  const command = !plan ? "" : plan.pr ? `gh pr merge ${plan.pr} --${method}` : `git merge --no-ff ${plan.branch}`;
  const conflict = error.includes("conflito");

  return (
    <Dialog label="Aprovar e mergear" width={620} top={140} onClose={onClose} onConfirm={run}>
      <div className="dhead">
        <div style={{ minWidth: 0, flex: 1 }}>
          <h2>Aprovar e mergear</h2>
          <span className="muted" style={{ fontSize: 13 }}>
            {!plan ? "Consultando o repositório…" : plan.pr ? "PR aberto no GitHub. O merge é feito com o gh." : "Sem PR aberto. O merge é local, na branch base."}
          </span>
        </div>
        <CloseButton onClick={onClose} />
      </div>
      <div className="dbody">
        {plan && (
          <div className="facts">
            {plan.pr_url && (
              <>
                <span>PR</span>
                <span className="mono ell">#{plan.pr} · {plan.pr_url}</span>
              </>
            )}
            <span>De</span>
            <span className="mono ell">{plan.branch}</span>
            <span>Para</span>
            <span className="mono ell">{plan.base}</span>
            <span>Mudanças</span>
            <span className="mono">
              {plan.commits} commits · <span style={{ color: "var(--done)" }}>+{agent.added}</span>{" "}
              <span style={{ color: "var(--del)" }}>−{agent.removed}</span>
            </span>
          </div>
        )}
        {plan?.blocker && (
          <div className="row" style={{ flexWrap: "wrap" }}>
            <span className="err" style={{ fontSize: 13 }}>{BLOCKERS[plan.blocker]}</span>
            {plan.blocker === "dirty" && (
              <button className="btn sm" onClick={() => ask("Faça o commit das mudanças pendentes.")}>Pedir ao agente para commitar</button>
            )}
          </div>
        )}
        {error && <pre className="cmd" style={{ maxHeight: 160, overflow: "auto" }}>{error}</pre>}
        {conflict && plan && (
          <button className="btn" onClick={() => ask(`Atualize a branch com ${plan.base} e resolva os conflitos.`)}>
            Pedir ao agente para resolver
          </button>
        )}
        {plan?.pr && (
          <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
            <span className="lbl">Método</span>
            <div className="row">
              {METHODS.map(([value, label]) => (
                <button key={value} className={`opt ${method === value ? "on" : ""}`} onClick={() => setMethod(value)}>{label}</button>
              ))}
            </div>
          </div>
        )}
        {!plan?.pr && plan && <span className="muted" style={{ fontSize: 13 }}>Nada é enviado ao remoto. Faça o push de <span className="mono">{plan.base}</span> quando quiser.</span>}
        <button className="checkrow" role="checkbox" aria-checked={cleanup} onClick={() => setCleanup(!cleanup)}>
          <span className={`check ${cleanup ? "on" : ""}`}>{cleanup && <Check size={12} />}</span>
          Depois do merge, arquivar o agente e remover o worktree
        </button>
      </div>
      <div className="dfoot">
        <span className="meta ell">{command}</span>
        <button className="btn ghost" onClick={onClose}>Cancelar</button>
        <button className="btn white" disabled={!plan || !!plan.blocker || busy} onClick={run}>
          {plan?.pr ? `Mergear PR #${plan.pr}` : `Mergear em ${plan?.base ?? "…"}`}
          <span className="kbd">Ctrl Enter</span>
        </button>
      </div>
    </Dialog>
  );
}
