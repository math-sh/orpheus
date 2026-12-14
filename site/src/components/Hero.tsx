import bg from "../assets/hero/bg.svg";
import filoA from "../assets/hero/filoA.svg";
import filoB from "../assets/hero/filoB.svg";
import note from "../assets/hero/note.svg";
import ring0 from "../assets/hero/ring0.svg";
import ring1 from "../assets/hero/ring1.svg";
import ring2 from "../assets/hero/ring2.svg";
import ring3 from "../assets/hero/ring3.svg";
import ring4 from "../assets/hero/ring4.svg";
import stars1 from "../assets/hero/stars1.svg";
import stars2 from "../assets/hero/stars2.svg";
import stringA from "../assets/hero/stringA.svg";
import stringB from "../assets/hero/stringB.svg";
import type { Copy } from "../i18n";
import { REPO } from "../links";
import { Button, Rich, WRAP } from "./ui";

const RINGS = [ring0, ring1, ring2, ring3, ring4];

// Position in % of the scene, brightness and animation delay of each note.
const NOTES = [
  [35.56, 37.18, 1, 0],
  [30, 21.79, 0.55, 1.6],
  [65, 30.77, 0.85, 0.8],
  [72.78, 17.95, 0.45, 2.8],
  [40.56, 10.26, 0.4, 3.6],
  [24.44, 44.87, 0.4, 2.2],
  [59.44, 44.87, 0.7, 4.1],
];

function Layer({ src, className = "", delay }: { src: string; className?: string; delay?: number }) {
  return <img src={src} alt="" className={`hx ${className}`} style={delay ? { animationDelay: `${delay}s` } : undefined} />;
}

function Scene({ label }: { label: string }) {
  return (
    <div role="img" aria-label={label} className="flex w-full max-w-[1440px] justify-center overflow-hidden">
      {/* Never narrower than 692px: phones crop the sides and keep the lyre. */}
      <div className="relative aspect-[360/156] w-[max(100%,692px)] flex-none">
        <Layer src={bg} />
        <Layer src={stars1} className="htw" />
        <Layer src={stars2} className="htw" delay={-1.6} />
        {RINGS.map((ring, i) => (
          <Layer key={ring} src={ring} className="hring" delay={i * 0.3} />
        ))}
        <Layer src={stringA} className="hstr" />
        <Layer src={stringB} className="hbend" />
        <div className="hfilo">
          <Layer src={filoA} className="hsing" />
          <Layer src={filoB} className="hshut" />
        </div>
        {NOTES.map(([x, y, opacity, delay]) => (
          <div key={delay} className="absolute inset-0" style={{ opacity }}>
            <img src={note} alt="" className="hn" style={{ left: `${x}%`, top: `${y}%`, animationDelay: `${delay}s` }} />
          </div>
        ))}
      </div>
    </div>
  );
}

export function Hero({ t }: { t: Copy }) {
  return (
    <div id="top" className="flex flex-col items-center">
      <Scene label={t.hero.alt} />
      <div className={`${WRAP} flex flex-col items-center gap-6 pt-10 text-center`}>
        <p className="flex items-center gap-2.5 rounded-full border border-line bg-s1 py-1.5 pr-3.5 pl-1.5 text-[13px] text-muted">
          <span className="rounded-full bg-text px-2 py-0.5 font-mono text-[11px] text-bg">{t.hero.badge}</span>
          {t.hero.news}
        </p>
        <h1 className="text-[clamp(34px,6.4vw,80px)] leading-none font-bold tracking-[-0.045em] text-balance">
          <span className="block">{t.hero.line1}</span>
          <span className="block">
            <Rich>{t.hero.line2}</Rich>
          </span>
        </h1>
        <p className="max-w-[34em] text-[19px] leading-relaxed text-muted">{t.hero.text}</p>
        <div className="flex flex-wrap justify-center gap-3">
          <Button href="#install" className="min-h-12">
            {t.hero.build}
          </Button>
          <Button href={REPO} variant="secondary" className="min-h-12">
            {t.hero.github}
          </Button>
        </div>
        <p className="font-mono text-xs text-faint">{t.hero.meta}</p>
      </div>
    </div>
  );
}
