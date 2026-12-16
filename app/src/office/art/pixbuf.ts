import { INK } from "./palette";

/** A small canvas drawn in whole art pixels. */
export class PixelBuf {
  readonly canvas: HTMLCanvasElement;
  readonly ctx: CanvasRenderingContext2D;

  constructor(readonly w: number, readonly h: number) {
    this.canvas = document.createElement("canvas");
    this.canvas.width = w;
    this.canvas.height = h;
    this.ctx = this.canvas.getContext("2d")!;
  }

  rect(x: number, y: number, w: number, h: number, color: string): this {
    this.ctx.fillStyle = color;
    this.ctx.fillRect(x, y, w, h);
    return this;
  }

  put(x: number, y: number, color: string): this {
    return this.rect(x, y, 1, 1, color);
  }

  /** A filled rectangle with a one pixel outline. */
  box(x: number, y: number, w: number, h: number, color: string, edge = INK): this {
    return this.rect(x, y, w, h, edge).rect(x + 1, y + 1, w - 2, h - 2, color);
  }
}

const cache = new Map<string, HTMLCanvasElement>();

/** Draws once per key. */
export function cached(key: string, w: number, h: number, draw: (b: PixelBuf) => void): HTMLCanvasElement {
  let out = cache.get(key);
  if (!out) {
    const b = new PixelBuf(w, h);
    draw(b);
    cache.set(key, (out = b.canvas));
  }
  return out;
}
