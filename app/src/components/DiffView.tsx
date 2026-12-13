import { useEffect, useMemo, useState } from "react";
import { api, type FileStat } from "../lib/ipc";
import { useApp } from "../store/app";
import { parsePatch } from "../store/board";

const CLASS = { add: "a", del: "d", hunk: "h", context: "" };

export function DiffView({ id }: { id: string }) {
  const fail = useApp((s) => s.fail);
  const stamp = useApp((s) => `${s.agents[id]?.added}:${s.agents[id]?.removed}`);
  const [diff, setDiff] = useState<{ files: FileStat[]; patch: string }>();
  const [selected, setSelected] = useState<string>();
  const parsed = useMemo(() => parsePatch(diff?.patch ?? ""), [diff]);

  useEffect(() => {
    let stale = false;
    Promise.all([api.diffStats(id), api.diffPatch(id)])
      .then(([files, patch]) => !stale && setDiff({ files, patch }))
      .catch((e) => fail(e, "Não foi possível ler o diff"));
    return () => {
      stale = true;
    };
  }, [id, stamp, fail]);

  if (!diff) return <p className="meta" style={{ padding: 16, flex: 1 }}>carregando…</p>;
  if (diff.files.length === 0) return <p className="meta" style={{ padding: 16, flex: 1 }}>nenhuma mudança</p>;
  const file = diff.files.find((f) => f.path === selected) ?? diff.files[0];

  return (
    <div style={{ flex: 1, minHeight: 0, display: "flex" }}>
      <div style={{ width: 260, flex: "none", borderRight: "1px solid var(--line)", padding: 8, display: "flex", flexDirection: "column", gap: 2, overflow: "auto" }}>
        {diff.files.map((f) => (
          <button key={f.path} title={f.path} className={`file ${f.path === file.path ? "on" : ""}`} style={{ flex: "none" }} onClick={() => setSelected(f.path)}>
            <span className="ell">{f.path}</span>
            <span style={{ marginLeft: "auto", whiteSpace: "nowrap" }}>
              <span style={{ color: "var(--done)" }}>+{f.added}</span> <span style={{ color: "var(--del)" }}>−{f.removed}</span>
            </span>
          </button>
        ))}
      </div>
      <div style={{ flex: 1, minWidth: 0, overflow: "auto", background: "var(--sunken)", padding: "8px 0" }}>
        <div className="meta" style={{ padding: "8px 16px 12px" }}>{file.path}</div>
        {(parsed.get(file.path) ?? []).map((line, i) => (
          <div key={i} className={`dl ${CLASS[line.kind]}`}>
            <span>{line.old}</span>
            <span>{line.new}</span>
            <span>{line.text}</span>
          </div>
        ))}
      </div>
    </div>
  );
}
