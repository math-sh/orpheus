import { Check } from "lucide-react";
import { useEffect, useState } from "react";
import { type Agent, api, type MergeMethod, type MergePlan } from "../lib/ipc";
import { useApp } from "../store/app";
import { CloseButton, Dialog } from "./ui";

const BLOCKERS: Record<NonNullable<MergePlan["blocker"]>, string> = {
  dirty: "The worktree has uncommitted changes.",
  unpushed: "The branch has commits the PR hasn't received yet. Push first.",
  not_on_base: "The base branch is not checked out in the project folder.",
  base_dirty: "The project folder has uncommitted changes.",
  empty: "There are no new commits to merge.",
};

const METHODS: [MergeMethod, string][] = [["squash", "Squash"], ["merge", "Merge commit"], ["rebase", "Rebase"]];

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
      .then(() => (toast({ text: "Instruction sent to the agent." }), onClose()))
      .catch((e) => fail(e, "The instruction was not sent"));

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
    toast({ text: plan.pr ? `PR #${plan.pr} merged into ${plan.base}.` : `${plan.branch} merged into ${plan.base}.` });
    if (cleanup) {
      // The worktree is only removed if it is clean.
      await api.archive(agent.id, true).then(() => open({ name: "board" })).catch((e) => fail(e, "The merge went through, but the worktree stayed"));
    }
  };

  const command = !plan ? "" : plan.pr ? `gh pr merge ${plan.pr} --${method}` : `git merge --no-ff ${plan.branch}`;
  const conflict = error.includes("conflict:");

  return (
    <Dialog label="Approve and merge" width={620} top={140} onClose={onClose} onConfirm={run}>
      <div className="dhead">
        <div style={{ minWidth: 0, flex: 1 }}>
          <h2>Approve and merge</h2>
          <span className="muted" style={{ fontSize: 13 }}>
            {!plan ? "Checking the repository…" : plan.pr ? "Open PR on GitHub. The merge is done with gh." : "No open PR. The merge is local, into the base branch."}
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
            <span>From</span>
            <span className="mono ell">{plan.branch}</span>
            <span>Into</span>
            <span className="mono ell">{plan.base}</span>
            <span>Changes</span>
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
              <button className="btn sm" onClick={() => ask("Commit the pending changes.")}>Ask the agent to commit</button>
            )}
          </div>
        )}
        {error && <pre className="cmd" style={{ maxHeight: 160, overflow: "auto" }}>{error}</pre>}
        {conflict && plan && (
          <button className="btn" onClick={() => ask(`Update the branch with ${plan.base} and resolve the conflicts.`)}>
            Ask the agent to resolve
          </button>
        )}
        {plan?.pr && (
          <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
            <span className="lbl">Method</span>
            <div className="row">
              {METHODS.map(([value, label]) => (
                <button key={value} className={`opt ${method === value ? "on" : ""}`} onClick={() => setMethod(value)}>{label}</button>
              ))}
            </div>
          </div>
        )}
        {!plan?.pr && plan && <span className="muted" style={{ fontSize: 13 }}>Nothing is sent to the remote. Push <span className="mono">{plan.base}</span> whenever you want.</span>}
        <button className="checkrow" role="checkbox" aria-checked={cleanup} onClick={() => setCleanup(!cleanup)}>
          <span className={`check ${cleanup ? "on" : ""}`}>{cleanup && <Check size={12} />}</span>
          After merging, archive the agent and remove the worktree
        </button>
      </div>
      <div className="dfoot">
        <span className="meta ell">{command}</span>
        <button className="btn ghost" onClick={onClose}>Cancel</button>
        <button className="btn white" disabled={!plan || !!plan.blocker || busy} onClick={run}>
          {plan?.pr ? `Merge PR #${plan.pr}` : `Merge into ${plan?.base ?? "…"}`}
          <span className="kbd">Ctrl Enter</span>
        </button>
      </div>
    </Dialog>
  );
}
