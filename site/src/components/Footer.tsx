import sleeping from "../../../design/sprites/filo-sleeping.svg";
import type { Copy } from "../i18n";
import { REPO } from "../links";
import { Button, Title } from "./ui";

export function Footer({ t }: { t: Copy }) {
  return (
    <footer className="mt-32 flex flex-col items-center gap-5 border-t border-line px-6 pt-16 pb-10 text-center">
      <img src={sleeping} alt={t.footer.mascot} className="h-[105px] w-[115px] [image-rendering:pixelated]" />
      <Title lines={t.footer.title} />
      <Button href="#install" className="min-h-12">
        {t.hero.build}
      </Button>
      <p className="mt-6 text-[13px] text-faint">
        © 2026 Nathan Ferreira · {t.footer.license} ·{" "}
        <a href={REPO} target="_blank" rel="noreferrer" className="text-muted hover:text-text">
          GitHub
        </a>{" "}
        · {t.footer.brands}
      </p>
    </footer>
  );
}
