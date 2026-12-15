import { Check, ChevronDown, ChevronRight, Plus, RefreshCw, Search } from "lucide-react";
import { useEffect, useState } from "react";
import { useApp } from "../store/app";
import { type Family, findModel, type ModelRow, modelName, modelRows } from "../store/models";
import { AgentIcon } from "./AgentIcon";
import { Popover } from "./Popover";

const CLI = { claude: "Claude Code", codex: "Codex" };

/** The CLI's list, asked for the first time something shows it. */
export function useCatalog(family: Family) {
  const catalog = useApp((s) => s.catalogs[family]);
  useEffect(() => useApp.getState().loadModels(family), [family]);
  return catalog;
}

/** A dropdown of the models of one CLI. `value` is `""` for the default. */
export function ModelChip(props: {
  family: Family;
  value: string;
  onPick: (value: string) => void;
  label?: string;
  /** What Default stands for, when Orpheus would pass a model anyway. */
  fallback?: string | null;
  icon?: boolean;
  wide?: boolean;
  /** Fills the width of its field, like an input. */
  full?: boolean;
}) {
  const { family, value, fallback } = props;
  const catalog = useCatalog(family);
  const shown = value ? modelName(catalog, value) : fallback ? `Default (${modelName(catalog, fallback)})` : "Default model";
  return (
    <Popover
      label={props.label ?? "Model"}
      width={380}
      className={`pick ${props.wide ? "wide" : ""} ${props.full ? "full" : ""}`}
      chip={
        <>
          {props.icon && <AgentIcon kind={family} />}
          <span className="ell">{shown}</span>
        </>
      }
    >
      {(close) => (
        <ModelPanel
          family={family}
          value={value}
          defaultHint={fallback ? `${modelName(catalog, fallback)}, from your Orpheus settings` : `what ${CLI[family]} is set to`}
          onPick={(next) => {
            props.onPick(next);
            close();
          }}
        />
      )}
    </Popover>
  );
}

function ModelPanel({ family, value, defaultHint, onPick }: { family: Family; value: string; defaultHint: string; onPick: (value: string) => void }) {
  const catalog = useCatalog(family);
  const [query, setQuery] = useState("");
  const [expanded, setExpanded] = useState(() => !!findModel(catalog, value)?.folded);
  const { top, folded, custom } = modelRows(catalog, query, value, defaultHint);
  const selected = value ? (findModel(catalog, value)?.value ?? value) : "";
  const open = expanded || query.trim() !== "";
  const missing = catalog?.source === "missing";
  const source = !catalog || catalog.source === "cli" ? (family === "claude" ? "from your Claude Code" : "from codex debug models") : missing ? "no list" : "built-in list";

  const row = (r: ModelRow) => (
    <button key={r.value} type="button" data-item className="item" aria-pressed={r.value === selected} onClick={() => onPick(r.value)} title={r.hint}>
      <span className="name">{r.name}</span>
      {r.hint !== r.name && <span className="meta ell">{r.hint}</span>}
      {r.value === selected && <Check size={14} className="tick" />}
    </button>
  );

  return (
    <>
      <div className="popsearch">
        <AgentIcon kind={family} />
        <input
          aria-label={`Search ${CLI[family]} models`}
          placeholder={`Search ${CLI[family]} models…`}
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          onKeyDown={(e) => {
            if (e.key !== "Enter" || e.ctrlKey) return;
            e.preventDefault();
            const match = query.trim() ? (top[0] ?? folded[0])?.value : selected;
            if (match !== undefined) onPick(match);
            else if (custom) onPick(custom);
          }}
        />
        <Search size={14} />
      </div>
      <div className="popbody">
        {top.map(row)}
        {!catalog && <p className="popnote">Asking {CLI[family]} for its models…</p>}
        {folded.length > 0 && !query.trim() && (
          <button type="button" data-item className="item fold-item" aria-expanded={expanded} onClick={() => setExpanded(!expanded)}>
            {expanded ? "Fewer models" : family === "claude" ? "Pinned and older versions" : `More models (${folded.length})`}
            {expanded ? <ChevronDown size={14} className="tick" /> : <ChevronRight size={14} className="tick" />}
          </button>
        )}
        {open && folded.map(row)}
        {custom && (
          <>
            <p className="popnote">No models match your search.</p>
            <button type="button" data-item className="item" onClick={() => onPick(custom)}>
              <Plus size={14} />
              <span className="ell">Use “{custom}” as a custom model</span>
            </button>
          </>
        )}
        {catalog?.problem && <p className={`popnote ${missing ? "" : "warn"}`}>{catalog.problem}</p>}
      </div>
      <div className="popfoot">
        <span className="meta">{source}</span>
        <button type="button" className="btn sm ghost" aria-label="Refresh the list" onClick={() => useApp.getState().loadModels(family, true)}>
          <RefreshCw size={14} />
        </button>
      </div>
    </>
  );
}
