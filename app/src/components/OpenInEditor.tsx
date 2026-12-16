import { ChevronDown, ExternalLink } from "lucide-react";
import { useState } from "react";
import { api, type FoundEditor } from "../lib/ipc";
import { useApp } from "../store/app";
import { Popover } from "./Popover";

/** Opens the task's folder in the user's own editor; the chevron picks another one. */
export function OpenInEditor({ agent, narrow }: { agent: string; narrow: boolean }) {
  const { fail, open } = useApp.getState();
  const configured = useApp((s) => s.settings.editor.open_command);
  const [found, setFound] = useState<FoundEditor[]>([]);
  const run = (command?: string) => api.openInEditor(agent, command).catch((e) => fail(e, "Could not open the editor"));
  const first = found.find((f) => f.command === configured) ?? (configured ? null : found[0]);

  return (
    <span className="row" style={{ gap: 0, flex: "none" }} onPointerEnter={() => void api.detectEditors().then(setFound)}>
      <button type="button" className="btn sm" style={{ borderTopRightRadius: 0, borderBottomRightRadius: 0 }} title="Open the task's folder in your editor" onClick={() => void run()}>
        <ExternalLink size={14} />
        {!narrow && "Open in editor"}
      </button>
      <Popover label="Choose an editor" width={268} className="btn sm" caret={false} chip={<ChevronDown size={14} />}>
        {(close) => (
          <div style={{ display: "flex", flexDirection: "column", padding: 4, overflow: "auto" }}>
            <span className="pophead">Open the folder with</span>
            {found.length === 0 && <p className="popnote">No editor found. Set a command in Settings.</p>}
            {found.map((f) => (
              <button
                key={f.id}
                type="button"
                className="item"
                data-item
                onClick={() => {
                  close();
                  void run(f.command);
                }}
              >
                <span style={{ flex: 1 }}>{f.label}</span>
                {f === first && <span className="meta">default</span>}
              </button>
            ))}
            <hr style={{ border: 0, borderTop: "1px solid var(--line)", margin: "4px 0" }} />
            <button type="button" className="item" data-item onClick={() => (close(), open({ name: "settings" }))}>
              Editor settings…
            </button>
          </div>
        )}
      </Popover>
    </span>
  );
}
