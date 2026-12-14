import { useEffect, useState } from "react";
import logo from "../../../design/sprites/logo-lit.svg";
import type { Copy, Lang } from "../i18n";
import { REPO } from "../links";
import { Button } from "./ui";

const LANGS: [Lang, string][] = [
  ["en", "EN"],
  ["pt", "PT"],
];

export function Header({ t, lang, setLang }: { t: Copy; lang: Lang; setLang: (lang: Lang) => void }) {
  const [scrolled, setScrolled] = useState(false);
  const [current, setCurrent] = useState("");

  useEffect(() => {
    const onScroll = () => {
      setScrolled(window.scrollY > 24);
      // The last of these whose top passed a third of the screen. "install" has a
      // button instead of a link, so nothing is underlined there.
      const passed = ["board", "review", "teams", "install", "faq"].filter((id) => document.getElementById(id)!.getBoundingClientRect().top < window.innerHeight / 3);
      setCurrent(`#${passed.at(-1) ?? ""}`);
    };
    onScroll();
    window.addEventListener("scroll", onScroll, { passive: true });
    return () => window.removeEventListener("scroll", onScroll);
  }, []);

  const links = [
    ["#board", t.nav.board],
    ["#review", t.nav.review],
    ["#teams", t.nav.teams],
    ["#faq", t.nav.faq],
  ];
  return (
    <header className="sticky top-0 z-50 px-3 pt-2">
      <div
        className={`mx-auto flex w-full max-w-[1096px] flex-wrap items-center justify-between gap-x-3 rounded-2xl border px-3 py-2 transition-colors duration-300 ${scrolled ? "border-line2 bg-s1/85 shadow-[0_12px_32px_#000000a0] backdrop-blur-md" : "border-transparent"}`}
      >
      <a href="#top" className="flex min-h-11 items-center gap-3">
        <img src={logo} alt="" className="h-8 w-[30px] [image-rendering:pixelated]" />
        <span className="text-[22px] font-bold tracking-[-0.03em]">orpheus</span>
      </a>
      <nav className="order-last flex w-full flex-wrap justify-center gap-6 font-mono text-xs tracking-[0.08em] uppercase md:order-none md:w-auto">
        {links.map(([href, label]) => (
          <a
            key={href}
            href={href}
            aria-current={current === href ? "true" : undefined}
            className="relative flex min-h-9 items-center text-muted after:absolute after:inset-x-0 after:bottom-1 after:h-px after:scale-x-0 after:bg-text after:transition-transform hover:text-text hover:after:scale-x-100 aria-current:text-text aria-current:after:scale-x-100 md:min-h-11"
          >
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
      </div>
    </header>
  );
}
