import { type Furniture, TILE } from "../layout";
import { cached, type PixelBuf } from "./pixbuf";
import * as C from "./palette";

interface Art {
  /** Pixels the drawing rises above its footprint. */
  up: number;
  draw: (b: PixelBuf, w: number, h: number, up: number) => void;
}

const ART: Record<Furniture["kind"], Art> = {
  desk: { up: 3, draw: (b, w, h, up) => {
    b.box(0, 0, w, h + up, C.WOOD_LIGHT);
    b.rect(1, 1, w - 2, 1, "#e6b183");
    b.rect(1, h + up - 7, w - 2, 6, C.WOOD_DARK);
    b.rect(1, h + up - 7, w - 2, 1, C.WOOD_DEEP);
    b.box(2, 4, 13, 5, C.PALE);
    b.rect(4, 6, 9, 1, C.GREY);
  } },
  chair: { up: 4, draw: (b) => {
    b.box(2, 3, 12, 14, C.BLUE);
    b.rect(3, 13, 10, 3, C.BLUE_DARK);
    b.rect(7, 17, 2, 2, C.INK).rect(4, 19, 8, 1, C.INK);
  } },
  stool: { up: 0, draw: (b) => {
    b.box(3, 6, 10, 7, C.GOLD);
    b.rect(4, 13, 2, 3, C.INK).rect(10, 13, 2, 3, C.INK);
  } },
  coffee: { up: 18, draw: (b) => {
    b.box(0, 18, 16, 16, C.WOOD_DARK);
    b.box(2, 0, 12, 20, C.SLATE);
    b.box(4, 2, 8, 5, C.NAVY);
    b.put(6, 4, C.GREEN).put(9, 4, C.RED);
    b.rect(5, 9, 6, 8, C.INK);
    b.box(6, 12, 5, 5, C.LIGHT);
  } },
  water: { up: 18, draw: (b) => {
    b.box(3, 0, 10, 15, "#a9dcef");
    b.rect(5, 2, 2, 9, C.LIGHT);
    b.box(2, 14, 12, 20, C.PALE);
    b.put(6, 19, C.BLUE).put(9, 19, C.RED);
    b.rect(5, 21, 6, 4, C.GREY);
  } },
  counter: { up: 8, draw: (b, w, h, up) => {
    b.box(0, 0, w, h + up, C.PALE);
    b.rect(1, up, w - 2, h - 1, C.SLATE);
    for (let x = 15; x < w - 1; x += 16) b.rect(x, up, 1, h - 1, C.INK);
    b.box(6, 1, 14, 6, C.GREY);
    b.box(w - 14, 0, 8, 7, C.RED);
  } },
  table: { up: 6, draw: (b, w, h, up) => {
    b.box(0, 0, w, h + up - 8, C.LIGHT);
    b.rect(1, h + up - 12, w - 2, 3, C.PALE);
    b.rect(3, h + up - 8, 3, 8, C.INK).rect(w - 6, h + up - 8, 3, 8, C.INK);
    b.box(12, 8, 6, 6, C.GOLD);
    b.box(w - 18, 14, 6, 6, C.BLUE);
  } },
  "coffee-table": { up: 2, draw: (b, w, h, up) => {
    b.box(0, 0, w, h + up - 3, C.WOOD_LIGHT);
    b.rect(2, h + up - 3, 2, 3, C.INK).rect(w - 4, h + up - 3, 2, 3, C.INK);
    b.box(9, 3, 12, 6, C.LIGHT);
    b.box(w - 14, 2, 6, 6, C.RED);
  } },
  sofa: { up: 14, draw: (b, w, h, up) => {
    const H = h + up;
    b.box(3, 0, w - 6, H - 6, C.GREEN_DARK);
    b.rect(4, 1, w - 8, 2, "#3d9463");
    b.box(3, up + 1, w - 6, h - 1, "#3d9463");
    for (let x = 16; x < w; x += 16) b.rect(x, 3, 1, H - 4, "#245f3e");
    b.box(0, up - 5, 7, h + 5, "#46a570");
    b.box(w - 7, up - 5, 7, h + 5, "#46a570");
  } },
  fridge: { up: 26, draw: (b, w, h, up) => {
    b.box(0, 0, w, h + up, C.PALE);
    b.rect(1, 1, w - 2, 2, C.LIGHT).rect(1, 16, w - 2, 1, C.INK);
    b.rect(11, 7, 2, 6, C.SLATE).rect(11, 21, 2, 9, C.SLATE);
    b.rect(4, 22, 4, 4, C.GOLD);
  } },
  lamp: { up: 28, draw: (b) => {
    b.box(1, 0, 14, 12, "#f3d58a");
    b.rect(7, 12, 2, 28, C.INK);
    b.box(3, 39, 10, 5, C.SLATE);
  } },
  pingpong: { up: 6, draw: (b, w, h, up) => {
    b.box(0, 0, w, h + up - 9, "#2f6f9f");
    b.rect(2, 2, w - 4, 1, C.LIGHT).rect(2, h + up - 12, w - 4, 1, C.LIGHT);
    b.box(w / 2 - 2, 0, 4, h + up - 9, C.PALE);
    b.box(12, 9, 6, 6, C.RED);
    b.rect(3, h + up - 9, 3, 9, C.INK).rect(w - 6, h + up - 9, 3, 9, C.INK);
  } },
  rug: { up: 0, draw: (b, w, h) => {
    b.rect(0, 0, w, h, "#0000001c");
    b.rect(3, 3, w - 6, h - 6, "#ffffff14");
    b.rect(5, 5, w - 10, h - 10, "#0000000d");
  } },
  shelf: { up: 30, draw: (b, w, h, up) => {
    b.box(0, 0, w, h + up, C.WOOD_DARK);
    const books = [C.RED, C.BLUE, C.GOLD, C.GREEN, C.PALE, "#a98be0"];
    for (let row = 0; row < 3; row++) {
      const y = 3 + row * 14;
      b.rect(2, y, w - 4, 12, C.WOOD_DEEP);
      for (let x = 3, i = row; x < w - 4; x += 3, i++)
        b.rect(x, y + 2 + (i % 3), 2, 10 - (i % 3), books[i % books.length]);
    }
  } },
  plant: { up: 22, draw: (b) => {
    b.box(1, 2, 14, 22, C.GREEN_DARK);
    b.rect(3, 5, 4, 6, C.GREEN).rect(9, 11, 4, 6, C.GREEN).rect(5, 17, 3, 4, C.GREEN);
    b.box(3, 24, 10, 14, "#c9714b");
    b.rect(3, 26, 10, 2, C.INK);
  } },
  window: { up: 0, draw: (b, w) => {
    b.box(1, 7, w - 2, 18, C.LIGHT);
    b.rect(3, 9, w - 6, 14, "#9fd4f2");
    b.rect(6, 12, 8, 3, C.LIGHT).rect(w - 14, 16, 7, 2, C.LIGHT);
    b.rect(w / 2 - 1, 9, 2, 14, C.LIGHT);
  } },
  whiteboard: { up: 0, draw: (b, w) => {
    b.box(1, 6, w - 2, 20, C.LIGHT);
    const notes = [C.GOLD, C.BLUE, C.GREEN, C.RED];
    for (let i = 0; i < 4; i++)
      for (let j = 0; j < 3 - (i % 2); j++) b.rect(5 + i * 15, 10 + j * 5, 9, 3, notes[i]);
  } },
  painting: { up: 0, draw: (b, w) => {
    b.box(1, 5, w - 2, 20, C.WOOD_DEEP);
    b.rect(3, 7, w - 6, 16, "#9fd4f2");
    b.rect(w - 11, 9, 5, 5, C.GOLD);
    b.rect(3, 17, w - 6, 6, C.GREEN).rect(7, 14, 9, 3, C.GREEN);
  } },
  poster: { up: 0, draw: (b) => {
    b.box(1, 5, 14, 20, C.NAVY);
    b.rect(4, 9, 8, 2, C.GREEN).rect(4, 13, 6, 2, C.BLUE).rect(4, 17, 8, 2, C.GOLD);
  } },
  clock: { up: 0, draw: (b) => {
    b.box(1, 9, 14, 14, C.LIGHT);
    b.rect(7, 12, 2, 5, C.INK).rect(7, 15, 5, 2, C.INK);
  } },
};

/** The sprite of a piece of furniture and where its top-left corner goes, in art pixels. */
export function furnitureSprite(f: Furniture) {
  const { up, draw } = ART[f.kind];
  const w = f.w * TILE;
  const h = f.h * TILE;
  return {
    image: cached(`${f.kind}:${f.w}x${f.h}`, w, h + up, (b) => draw(b, w, h, up)),
    x: f.x * TILE,
    y: f.y * TILE - up,
  };
}
