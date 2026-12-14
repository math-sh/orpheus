import cat from "../../../design/sprites/avatars/cat.svg";
import fox from "../../../design/sprites/avatars/fox.svg";
import frog from "../../../design/sprites/avatars/frog.svg";
import owl from "../../../design/sprites/avatars/owl.svg";
import type { Copy } from "../i18n";
import { Card, Section } from "./ui";

function Node({ img, name, text, lead }: { img: string; name: string; text: string; lead?: boolean }) {
  return (
    <div className={`flex items-center gap-3 rounded-xl border bg-s2 px-4 py-3 ${lead ? "border-faint" : "border-line"}`}>
      <img src={img} alt="" className="size-8 flex-none [image-rendering:pixelated]" />
      <div className="flex min-w-0 flex-col">
        <span className="font-mono text-[13px]">{name}</span>
        <span className="text-[13px] text-faint">{text}</span>
      </div>
    </div>
  );
}

const WORKERS = [owl, frog, cat];

export function Teams({ t }: { t: Copy }) {
  const { teams } = t;
  return (
    <Section id="teams" eyebrow={teams.eyebrow} title={teams.title} text={teams.text}>
      <div className="flex flex-col items-center rounded-2xl border border-line bg-s1 px-5 py-8">
        <Node img={fox} name={teams.coordinator[0]} text={teams.coordinator[1]} lead />
        <div className="h-7 w-px bg-line2" />
        <div className="grid grid-cols-[repeat(auto-fit,minmax(min(100%,220px),1fr))] gap-3 self-stretch border-t border-line2 pt-5">
          {teams.workers.map(([name, text], i) => (
            <Node key={name} img={WORKERS[i]} name={name} text={text} />
          ))}
        </div>
      </div>
      <div className="grid grid-cols-[repeat(auto-fit,minmax(min(100%,300px),1fr))] gap-4">
        {teams.cards.map(([tag, title, text]) => (
          <Card key={tag} tag={tag} title={title} text={text} />
        ))}
      </div>
    </Section>
  );
}
