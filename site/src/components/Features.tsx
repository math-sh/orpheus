import type { Copy } from "../i18n";
import { Reveal } from "./Reveal";
import { Card, Section } from "./ui";

export function Features({ t }: { t: Copy }) {
  return (
    <Section id="more" eyebrow={t.features.eyebrow} title={t.features.title}>
      <div className="grid grid-cols-[repeat(auto-fit,minmax(min(100%,300px),1fr))] gap-4">
        {t.features.cards.map(([tag, title, text], i) => (
          <Reveal key={i} delay={(i % 3) * 110}>
            <Card tag={tag} title={title} text={text} />
          </Reveal>
        ))}
      </div>
    </Section>
  );
}
