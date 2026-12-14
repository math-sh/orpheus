import type { Copy } from "../i18n";
import { useReducedMotion, useSeen, useTick } from "../motion";
import { Reveal } from "./Reveal";
import { Card, Section } from "./ui";

export function Steps({ t }: { t: Copy }) {
  const [ref, seen] = useSeen<HTMLDivElement>();
  const reduced = useReducedMotion();
  const tick = useTick(2000, seen && !reduced);
  const active = reduced ? -1 : tick % t.steps.items.length;

  return (
    <Section id="flow" eyebrow={t.steps.eyebrow} title={t.steps.title}>
      <div ref={ref} className="grid grid-cols-[repeat(auto-fit,minmax(min(100%,250px),1fr))] gap-4">
        {t.steps.items.map(([title, text], i) => (
          <Reveal key={i} delay={i * 110} className="flex flex-col gap-3">
            <div className="h-0.5 overflow-hidden rounded bg-line">{seen && i === active && <div className="fill h-full bg-text" />}</div>
            <div className="flex-1">
              <Card tag={`0${i + 1}`} title={title} text={text} active={i === active} />
            </div>
          </Reveal>
        ))}
      </div>
    </Section>
  );
}
