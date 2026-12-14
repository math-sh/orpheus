import type { Copy } from "../i18n";
import { Section } from "./ui";

export function Faq({ t }: { t: Copy }) {
  return (
    <Section id="faq" eyebrow={t.faq.eyebrow} title={t.faq.title}>
      <div className="border-t border-line">
        {t.faq.items.map(([question, answer], i) => (
          // Keyed by position so an open answer stays open when the language changes.
          <details key={i} className="border-b border-line">
            <summary className="py-5 text-lg font-semibold">{question}</summary>
            <p className="mb-5 max-w-[40em] leading-relaxed text-muted">{answer}</p>
          </details>
        ))}
      </div>
    </Section>
  );
}
