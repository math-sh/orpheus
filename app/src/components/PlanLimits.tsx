import { useEffect, useState } from "react";
import { useApp } from "../store/app";
import { clock, elapsed, limitState } from "../store/board";

const CHIPS = { near: "Near limit", reached: "Limit reached" };

export function PlanLimits() {
  const usage = useApp((s) => s.usage);
  const [now, setNow] = useState(Date.now);
  useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), 30_000);
    return () => clearInterval(timer);
  }, []);
  const providers = [...usage].sort((a, b) => a.provider.localeCompare(b.provider));

  return (
    <section style={{ maxWidth: 760, display: "flex", flexDirection: "column", gap: 6, marginBottom: 28 }}>
      <h2 style={{ fontSize: 16 }}>Plan limits</h2>
      {!providers.length && (
        <span className="meta">Nothing reported yet. The numbers arrive with an agent's answers, on a Claude or ChatGPT plan.</span>
      )}
      {providers.map((u) => {
        const name = u.provider === "claude" ? "Claude" : "Codex";
        const age = elapsed(u.updated_at, now);
        return (
          <div key={u.provider} className="botcard" style={{ borderStyle: "solid", borderWidth: 1, flexDirection: "column", alignItems: "stretch", gap: 8 }}>
            <span className="row">
              <span style={{ fontWeight: 600 }}>{name}</span>
              <span className="meta" style={{ marginLeft: "auto" }}>{age === "now" ? "updated now" : `updated ${age} ago`}</span>
            </span>
            {u.windows.map((w) => {
              const state = limitState(w, now);
              const used = state === "reset" ? 0 : Math.round(w.used_percent);
              return (
                <div key={w.label} className={`limit ${state}`}>
                  <span style={{ width: 90 }}>{w.label}</span>
                  <span className="bar" role="meter" aria-label={`${name} ${w.label}`} aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.min(used, 100)}>
                    <span style={{ width: `${Math.min(used, 100)}%` }} />
                  </span>
                  {(state === "near" || state === "reached") && <span className={`chip ${state}`}>{CHIPS[state]}</span>}
                  <span className="mono" style={{ width: 44, textAlign: "right", fontSize: 13 }}>{state === "reset" ? "—" : `${used}%`}</span>
                  <span className="meta" style={{ width: 150, textAlign: "right" }}>
                    {w.resets_at === null ? "" : `${state === "reset" ? "reset" : "resets"} ${clock(w.resets_at, now)}`}
                  </span>
                </div>
              );
            })}
          </div>
        );
      })}
    </section>
  );
}
