import type { CSSProperties, ReactNode } from "react";
import { useSeen } from "../motion";

/** Fades its content in the first time it is scrolled to. */
export function Reveal({ children, delay = 0, className = "" }: { children: ReactNode; delay?: number; className?: string }) {
  const [ref, seen] = useSeen<HTMLDivElement>();
  return (
    <div ref={ref} data-seen={seen || undefined} className={`reveal ${className}`} style={{ "--delay": `${delay}ms` } as CSSProperties}>
      {children}
    </div>
  );
}
