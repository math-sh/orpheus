import { useEffect, useState } from "react";
import type { Copy, Lang } from "../i18n";
import { GUIDE, REPO } from "../links";
import { Rich, Section } from "./ui";

const COMMANDS = `git clone ${REPO}.git
cd orpheus/app
npm install
npm run tauri build -- --no-bundle`;

export function Install({ t, lang }: { t: Copy; lang: Lang }) {
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    if (!copied) return;
    const timer = setTimeout(() => setCopied(false), 2000);
    return () => clearTimeout(timer);
  }, [copied]);

  return (
    <Section id="install" eyebrow={t.install.eyebrow} title={t.install.title} text={t.install.text}>
      <div className="relative rounded-[14px] border border-line bg-sunken">
        {/* The clipboard only exists on https and localhost. */}
        <button
          type="button"
          onClick={() => navigator.clipboard?.writeText(COMMANDS).then(() => setCopied(true), () => {})}
          className="absolute top-3 right-3 min-h-11 rounded-lg border border-line bg-s2 px-3.5 text-[13px] text-muted hover:text-text"
        >
          <span aria-live="polite">{copied ? t.install.copied : t.install.copy}</span>
        </button>
        <pre className="overflow-x-auto px-6 pt-16 pb-6 font-mono text-sm leading-8 text-code sm:pt-6 sm:pr-28">{COMMANDS}</pre>
      </div>
      <p className="text-[17px] leading-relaxed text-muted">
        <Rich>{t.install.then}</Rich>{" "}
        <a href={GUIDE[lang]} target="_blank" rel="noreferrer" className="text-text underline underline-offset-4">
          {t.install.guide}
        </a>
        .
      </p>
    </Section>
  );
}
