// Draws one frame of the office: art pixels scaled by the camera, names in screen pixels.
import { body, BODY_H, BODY_W, shirtFor } from "./art/body";
import { furnitureSprite } from "./art/furniture";
import { bubble, iconFor } from "./art/icons";
import { cached } from "./art/pixbuf";
import { INK } from "./art/palette";
import { monitor, MONITOR_H, MONITOR_W, screenFor } from "./art/screens";
import { drawSurfaces } from "./art/surfaces";
import type { Camera } from "./camera";
import { type Office, TILE } from "./layout";
import type { Character, Sim } from "./sim";

const HEAD = 16;
const FRAME_MS = 450;
const STEP_MS = 150;

/** Top of the bot's head, in art pixels. */
function top(c: Character) {
  const seated = c.pose === "sit" || c.pose === "type" || c.pose === "sleep";
  return Math.round(c.y) + TILE / 2 - (seated ? 26 : 28);
}

/** The bot under this point, the one drawn in front first. */
export function hit(sim: Sim, x: number, y: number): Character | null {
  let found: Character | null = null;
  for (const c of sim.characters.values()) {
    if (Math.abs(x - c.x) > HEAD / 2 + 1 || y < top(c) || y > c.y + TILE / 2) continue;
    if (!found || c.y > found.y) found = c;
  }
  return found;
}

export class Renderer {
  private surfaces: HTMLCanvasElement;
  /** The frame at a whole scale, before it is brought down to the camera's. */
  private sharp = document.createElement("canvas");
  private heads = new Map<string, HTMLImageElement>();

  constructor(private office: Office) {
    this.surfaces = drawSurfaces(office);
  }

  private head(url: string, away: boolean): CanvasImageSource | null {
    let img = this.heads.get(url);
    if (!img) {
      img = new Image();
      img.src = url;
      this.heads.set(url, img);
    }
    if (!img.complete || !img.naturalWidth) return null;
    const loaded = img;
    // From behind, the avatar is shaded: there is no face to show.
    return cached(`head:${away}:${url}`, HEAD, HEAD, (b) => {
      b.ctx.imageSmoothingEnabled = false;
      b.ctx.drawImage(loaded, 0, 0, HEAD, HEAD);
      if (away) {
        b.ctx.globalCompositeOperation = "source-atop";
        b.rect(0, 0, HEAD, HEAD, "#14151d8c");
      }
    });
  }

  draw(
    out: CanvasRenderingContext2D, cam: Camera, sim: Sim, now: number,
    avatars: Record<string, string>, hovered: string | null, dpr: number,
  ) {
    // Between whole scales, pixels are enlarged to the next one and then smoothed down,
    // which keeps them even. Nearest neighbour alone would make some wider than others.
    const k = Math.ceil(cam.scale);
    const w = this.office.cols * TILE * k;
    const h = this.office.rows * TILE * k;
    if (this.sharp.width !== w || this.sharp.height !== h) {
      this.sharp.width = w;
      this.sharp.height = h;
    }
    const ctx = this.sharp.getContext("2d")!;
    ctx.imageSmoothingEnabled = false;
    ctx.setTransform(k, 0, 0, k, 0, 0);
    ctx.drawImage(this.surfaces, 0, 0);
    for (const item of this.office.wallItems) {
      const s = furnitureSprite(item);
      ctx.drawImage(s.image, s.x, s.y);
    }

    const frame = sim.still ? 0 : ((Math.floor(now / FRAME_MS) % 2) as 0 | 1);
    const layers: { depth: number; paint: () => void }[] = [];
    for (const f of this.office.furniture) {
      const s = furnitureSprite(f);
      // A chair facing the camera is behind its sitter; one facing away, in front of their legs.
      const desk = f.owner ? this.office.desks[f.owner] : undefined;
      layers.push({
        depth: f.kind === "rug" ? -1 : (f.y + f.h) * TILE - (f.kind === "chair" || f.kind === "stool" || f.kind === "sofa" ? TILE : 0),
        paint: () => {
          ctx.drawImage(s.image, s.x, s.y);
          if (f.kind !== "desk") return;
          const owner = f.owner ? sim.characters.get(f.owner) : undefined;
          const atDesk = owner && desk && !owner.path.length && owner.tile.x === desk.tile.x && owner.tile.y === desk.tile.y;
          const mode = atDesk && owner.pose !== "sleep" ? screenFor(owner.activity) : "off";
          const mx = f.x * TILE + TILE - 1;
          ctx.drawImage(monitor(mode, frame), mx, f.y * TILE - MONITOR_H + 10, MONITOR_W, MONITOR_H);
        },
      });
    }
    for (const c of sim.characters.values()) {
      layers.push({
        depth: c.y + TILE / 2 - 1,
        paint: () => {
          const x = Math.round(c.x);
          const y = top(c);
          const step = sim.still ? 0 : c.pose === "walk" ? Math.floor(now / STEP_MS) : frame;
          ctx.fillStyle = "#00000030";
          ctx.fillRect(x - 7, Math.round(c.y) + 5, 14, 3);
          ctx.drawImage(body(c.pose, c.dir, step, shirtFor(c.name)), x - BODY_W / 2, y + HEAD - 2, BODY_W, BODY_H);
          const head = this.head(avatars[c.name], c.dir === "up");
          const nod = c.pose === "sleep" ? 3 : 0;
          if (!head) return;
          if (c.dir === "left") {
            ctx.save();
            ctx.translate(x, 0);
            ctx.scale(-1, 1);
            ctx.drawImage(head, -HEAD / 2, y + nod);
            ctx.restore();
          } else ctx.drawImage(head, x - HEAD / 2, y + nod);
        },
      });
    }
    layers.sort((a, b) => a.depth - b.depth);
    for (const l of layers) l.paint();

    for (const c of sim.characters.values()) {
      const icon = iconFor(c.activity, c.pose);
      if (icon) ctx.drawImage(bubble(icon, frame), Math.round(c.x) - 8, top(c) - 17);
    }

    out.setTransform(1, 0, 0, 1, 0, 0);
    out.clearRect(0, 0, out.canvas.width, out.canvas.height);
    out.imageSmoothingEnabled = cam.scale !== k;
    out.imageSmoothingQuality = "high";
    out.drawImage(this.sharp, cam.x, cam.y, (w / k) * cam.scale, (h / k) * cam.scale);
    out.font = `${10 * dpr}px "JetBrains Mono", monospace`;
    out.textAlign = "center";
    out.textBaseline = "middle";
    for (const c of sim.characters.values()) {
      const text = c.name.length > 14 ? `${c.name.slice(0, 13)}…` : c.name;
      const w = out.measureText(text).width + 10 * dpr;
      const h = 15 * dpr;
      const x = cam.x + c.x * cam.scale;
      // At its desk the name goes under the desk, not over it.
      const desk = this.office.desks[c.name];
      const seated = !c.path.length && desk?.tile.x === c.tile.x && desk.tile.y === c.tile.y;
      const y = cam.y + (c.y + TILE / 2 + (seated ? TILE : 0)) * cam.scale + h / 2;
      out.fillStyle = c.name === hovered ? INK : "#0a0a0ad9";
      out.beginPath();
      out.roundRect(x - w / 2, y - h / 2, w, h, 5 * dpr);
      out.fill();
      out.fillStyle = c.name === hovered ? "#ffffff" : "#b4b4b4";
      out.fillText(text, x, y);
    }
  }
}
