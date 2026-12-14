import type { Copy } from "../i18n";
import { Card, Section } from "./ui";

export function Steps({ t }: { t: Copy }) {
  return (
    <Section id="flow" eyebrow={t.steps.eyebrow} title={t.steps.title}>
      <div className="grid grid-cols-[repeat(auto-fit,minmax(min(100%,250px),1fr))] gap-4">
        {t.steps.items.map(([title, text], i) => (
          <Card key={title} tag={`0${i + 1}`} title={title} text={text} />
        ))}
      </div>
    </Section>
  );
}
