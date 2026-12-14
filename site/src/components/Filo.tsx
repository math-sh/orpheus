import { useEffect, useState, type ReactNode } from "react";
import filo from "../../../design/sprites/filo.svg";
import { useReducedMotion, useSeen } from "../motion";
import { Rich } from "./ui";

/** The mascot, perched on `children`, typing what it has to say once on screen. */
export function Filo({ name, text, children }: { name: string; text: string; children: ReactNode }) {
  const [ref, seen] = useSeen<HTMLDivElement>();
  const reduced = useReducedMotion();
  const [typed, setTyped] = useState({ text, count: 0 });
  // A new text starts from zero in the same render, so it never flashes whole.
  const count = typed.text === text ? typed.count : 0;

  useEffect(() => {
    if (!seen || reduced || count >= text.length) return;
    const timer = setTimeout(() => setTyped({ text, count: count + 1 }), 22);
    return () => clearTimeout(timer);
  }, [seen, reduced, count, text]);

  return (
    // No gap: the shadow under its feet has to touch the edge of the box.
    <div className="flex flex-col">
    <div ref={ref} className="flex items-end gap-4 pl-4">
      <img src={filo} alt={name} className="hop h-[63px] w-[69px] flex-none [image-rendering:pixelated]" />
      <p className="mb-3 max-w-[30em] rounded-[14px] rounded-bl-sm border border-line2 bg-s1 px-4 py-3 text-[15px] text-code">
        <span className="sr-only">{text.replace(/[`*]/g, "")}</span>
        <span aria-hidden="true">
          <Rich shown={reduced ? undefined : count}>{text}</Rich>
        </span>
      </p>
    </div>
    {children}
    </div>
  );
}
