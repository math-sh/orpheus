import logo from "../../../design/sprites/logo-lit.svg";
import type { Copy, Lang } from "../i18n";
import { REPO } from "../links";
import { Button, WRAP } from "./ui";

const LANGS: [Lang, string][] = [
  ["en", "EN"],
  ["pt", "PT"],
];

export function Header({ t, lang, setLang }: { t: Copy; lang: Lang; setLang: (lang: Lang) => void }) {
  const links = [
    ["#board", t.nav.board],
    ["#review", t.nav.review],
    ["#teams", t.nav.teams],
    ["#faq", t.nav.faq],
  ];
  return (
    <header className={`${WRAP} flex flex-wrap items-center justify-between gap-3 py-4`}>
      <a href="#top" className="flex min-h-11 items-center gap-3">
        <img src={logo} alt="" className="h-8 w-[30px] [image-rendering:pixelated]" />
        <span className="text-[22px] font-bold tracking-[-0.03em]">orpheus</span>
      </a>
      <nav className="order-last flex w-full flex-wrap justify-center gap-6 font-mono text-xs tracking-[0.08em] uppercase md:order-none md:w-auto">
        {links.map(([href, label]) => (
          <a key={href} href={href} className="flex min-h-11 items-center text-muted hover:text-text">
            {label}
          </a>
        ))}
      </nav>
      <div className="flex items-center gap-2">
        <div role="group" aria-label={t.nav.lang} className="flex rounded-xl border border-line p-0.5 font-mono text-xs">
          {LANGS.map(([id, label]) => (
            <button
              key={id}
              type="button"
              aria-pressed={lang === id}
              onClick={() => setLang(id)}
              className="min-h-10 min-w-10 rounded-[10px] text-faint aria-pressed:bg-s3 aria-pressed:text-text"
            >
              {label}
            </button>
          ))}
        </div>
        <Button href={REPO} variant="secondary" className="max-sm:hidden">
          GitHub
        </Button>
        <Button href="#install">{t.nav.install}</Button>
      </div>
    </header>
  );
}
