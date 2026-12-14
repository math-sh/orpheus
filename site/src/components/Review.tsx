import review from "../../../docs/images/review.png";
import type { Copy } from "../i18n";
import { Section } from "./ui";

export function Review({ t }: { t: Copy }) {
  return (
    <Section id="review" eyebrow={t.review.eyebrow} title={t.review.title} text={t.review.text}>
      <img src={review} alt={t.review.alt} width={2560} height={1520} loading="lazy" className="h-auto w-full rounded-2xl border border-line" />
    </Section>
  );
}
