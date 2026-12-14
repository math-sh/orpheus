import { ChevronDown } from "lucide-react";
import { type CSSProperties, type KeyboardEvent, type ReactNode, useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";

/** Room a panel wants below its button before it opens above it. */
const ENOUGH = 360;

/**
 * A chip that opens a panel. The panel lives on the body so a dialog can't clip
 * it. ↑↓ move between its `[data-item]` elements; Esc closes it and nothing else.
 */
export function Popover(props: {
  label: string;
  chip: ReactNode;
  width: number;
  className?: string;
  title?: string;
  caret?: boolean;
  children: (close: () => void) => ReactNode;
}) {
  const [open, setOpen] = useState(false);
  const [place, setPlace] = useState<CSSProperties>({});
  const trigger = useRef<HTMLButtonElement>(null);
  const panel = useRef<HTMLDivElement>(null);
  const close = useCallback(() => {
    setOpen(false);
    trigger.current?.focus();
  }, []);

  useLayoutEffect(() => {
    if (!open) return;
    const position = () => {
      const at = trigger.current!.getBoundingClientRect();
      const below = window.innerHeight - at.bottom - 14;
      const above = at.top - 14;
      const down = below >= ENOUGH || below >= above;
      setPlace({
        left: Math.max(8, Math.min(at.left, window.innerWidth - props.width - 8)),
        width: props.width,
        maxHeight: down ? below : above,
        ...(down ? { top: at.bottom + 6 } : { bottom: window.innerHeight - at.top + 6 }),
      });
    };
    position();
    window.addEventListener("resize", position);
    window.addEventListener("scroll", position, true);
    return () => {
      window.removeEventListener("resize", position);
      window.removeEventListener("scroll", position, true);
    };
  }, [open, props.width]);

  useEffect(() => {
    if (!open) return;
    const find = (selector: string) => panel.current?.querySelector<HTMLElement>(selector);
    const first = find("input") ?? find("[aria-pressed=true]") ?? find("[data-item]:not(:disabled)");
    (first ?? panel.current)?.focus();
    const outside = (e: PointerEvent) => {
      const target = e.target as Node;
      if (!panel.current?.contains(target) && !trigger.current?.contains(target)) setOpen(false);
    };
    document.addEventListener("pointerdown", outside, true);
    return () => document.removeEventListener("pointerdown", outside, true);
  }, [open]);

  const keys = (e: KeyboardEvent) => {
    if (!open) return;
    const stop = () => (e.preventDefault(), e.stopPropagation());
    if (e.key === "Escape") {
      stop();
      close();
      return;
    }
    const inside = panel.current;
    if (!inside?.contains(e.target as Node)) return;
    const items = [...inside.querySelectorAll<HTMLElement>("[data-item]:not(:disabled)")];
    const at = items.indexOf(e.target as HTMLElement);
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      stop();
      const step = e.key === "ArrowDown" ? 1 : -1;
      items[at < 0 ? (step > 0 ? 0 : items.length - 1) : (at + step + items.length) % items.length]?.focus();
    } else if (e.key === "Tab") {
      // The panel is at the end of the page: tabbing past it goes back to the chip.
      const all = [...inside.querySelectorAll<HTMLElement>("input, button:not(:disabled)")];
      if (e.target === (e.shiftKey ? all[0] : all[all.length - 1])) {
        stop();
        close();
      }
    }
  };

  return (
    <span className="popwrap" onKeyDown={keys}>
      <button
        ref={trigger}
        type="button"
        className={`${props.className ?? "pick"} ${open ? "open" : ""}`}
        title={props.title}
        aria-label={props.label}
        aria-haspopup="dialog"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
      >
        {props.chip}
        {(props.caret ?? true) && <ChevronDown size={14} className="caret" />}
      </button>
      {open &&
        createPortal(
          <div ref={panel} tabIndex={-1} className="pop" role="dialog" aria-label={props.label} style={place}>
            {props.children(close)}
          </div>,
          document.body,
        )}
    </span>
  );
}
