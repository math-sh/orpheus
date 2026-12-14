import type { AnchorHTMLAttributes, ReactNode } from "react";

export const WRAP = "mx-auto w-full max-w-[1120px] px-6";

/** Renders `code`, **bold** and *your turn* marks of the copy. */
export function Rich({ children }: { children: string }) {
  return children.split(/(`[^`]+`|\*\*[^*]+\*\*|\*[^*]+\*)/).map((part, i) => {
    if (part.startsWith("`"))
      return (
        <code key={i} className="font-mono text-[0.92em] text-text">
          {part.slice(1, -1)}
        </code>
      );
    if (part.startsWith("**")) return <b key={i}>{part.slice(2, -2)}</b>;
    if (part.startsWith("*"))
      return (
        <span key={i} className="text-turn">
          {part.slice(1, -1)}
        </span>
      );
    return part;
  });
}

export function Title({ lines }: { lines: string[] }) {
  return (
    <h2 className="text-[clamp(32px,4.6vw,52px)] leading-[1.05] font-bold tracking-[-0.035em] text-balance">
      {lines.map((line, i) => (
        <span key={i} className="block">
          {line}
        </span>
      ))}
    </h2>
  );
}

export function Section(props: { id: string; eyebrow: string; title: string[]; text?: string; children: ReactNode }) {
  return (
    <section id={props.id} className={`${WRAP} flex flex-col gap-8 pt-28`}>
      <div className="flex flex-col gap-4">
        <p className="font-mono text-xs tracking-[0.16em] text-faint uppercase">{props.eyebrow}</p>
        <Title lines={props.title} />
        {props.text && <p className="max-w-[34em] text-[17px] leading-relaxed text-muted">{props.text}</p>}
      </div>
      {props.children}
    </section>
  );
}

export function Card({ tag, title, text }: { tag: string; title: string; text: string }) {
  return (
    <div className="flex flex-col gap-3 rounded-[14px] border border-line bg-s1 p-6">
      <span className="font-mono text-xs text-faint">{tag}</span>
      <h3 className="text-xl font-semibold tracking-[-0.015em]">{title}</h3>
      <p className="text-[15px] leading-relaxed text-muted">
        <Rich>{text}</Rich>
      </p>
    </div>
  );
}

const variants = {
  primary: "bg-text text-bg hover:bg-white",
  secondary: "border border-line2 bg-s1 text-text hover:bg-s3",
};

export function Button({ variant = "primary", className = "", ...props }: AnchorHTMLAttributes<HTMLAnchorElement> & { variant?: keyof typeof variants }) {
  const external = props.href?.startsWith("http");
  return (
    <a
      {...props}
      {...(external && { target: "_blank", rel: "noreferrer" })}
      className={`inline-flex min-h-11 items-center justify-center rounded-xl px-5 text-[15px] font-semibold ${variants[variant]} ${className}`}
    />
  );
}
