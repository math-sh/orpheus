// The body under a bot's avatar. 20 wide so raised arms fit; the head is drawn apart.
import type { Dir } from "../layout";
import type { Pose } from "../sim";
import { cached, type PixelBuf } from "./pixbuf";
import * as C from "./palette";

export const BODY_W = 20;
export const BODY_H = 16;

function draw(b: PixelBuf, pose: Pose, dir: Dir, frame: number, shirt: string) {
  const skin = C.PALE;
  const arm = (x: number, y: number, h: number) => b.box(x, y, 4, h, shirt).rect(x + 1, y + h - 2, 2, 1, skin);
  const seated = pose === "sit" || pose === "type" || pose === "sleep";
  b.box(5, 0, 10, 10, shirt);
  if (seated) {
    b.box(5, 9, 10, 5, C.NAVY);
  } else {
    const step = pose === "walk" ? [0, 2, 0, -2][frame % 4] : 0;
    b.box(5, 9, 5, 7 - Math.max(0, step), C.NAVY);
    b.box(10, 9, 5, 7 - Math.max(0, -step), C.NAVY);
  }
  const f = frame % 2;
  switch (pose) {
    case "type":
      arm(2, f ? 2 : 1, 7);
      arm(14, f ? 1 : 2, 7);
      break;
    case "wave":
      arm(2, 1, 8);
      arm(f ? 16 : 15, 0, 5);
      break;
    case "cheer":
      arm(f ? 1 : 2, 0, 5);
      arm(f ? 15 : 14, 0, 5);
      break;
    case "coffee": {
      arm(2, 1, 8);
      arm(14, 1, 6);
      if (dir !== "up") b.box(13, f ? 4 : 5, 6, 6, C.LIGHT);
      break;
    }
    case "walk": {
      const swing = [0, 1, 0, -1][frame % 4];
      arm(2, 1, 8 + swing);
      arm(14, 1, 8 - swing);
      break;
    }
    default:
      arm(2, 1, 8);
      arm(14, 1, 8);
  }
}

export function body(pose: Pose, dir: Dir, frame: number, shirt: string): HTMLCanvasElement {
  const f = frame % (pose === "walk" ? 4 : 2);
  return cached(`body:${pose}:${dir}:${f}:${shirt}`, BODY_W, BODY_H, (b) => draw(b, pose, dir, f, shirt));
}

export function shirtFor(name: string): string {
  const hash = [...name].reduce((h, c) => (Math.imul(h, 31) + c.charCodeAt(0)) >>> 0, 11);
  return C.SHIRTS[hash % C.SHIRTS.length];
}
