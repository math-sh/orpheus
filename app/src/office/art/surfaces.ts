import { type Office, type RoomKind, TILE, WALL_ROWS } from "../layout";
import { PixelBuf } from "./pixbuf";
import * as C from "./palette";

const WALLS: Record<RoomKind, [string, string, string]> = {
  work: ["#dcdde4", "#c8cad4", "#9da1b0"],
  kitchen: ["#e8dfcd", "#d6cab2", "#ad9f85"],
  lounge: ["#d3ddd6", "#bdcbc1", "#92a398"],
};

function floor(b: PixelBuf, kind: RoomKind, x: number, y: number, tx: number, ty: number) {
  if (kind === "work") {
    b.rect(x, y, TILE, TILE, "#b98a63");
    for (let row = 0; row < 2; row++) {
      b.rect(x, y + row * 8 + 7, TILE, 1, "#a87a56");
      if ((tx + (ty * 2 + row) * 2) % 3 === 0) b.rect(x + 7, y + row * 8, 1, 7, "#a87a56");
    }
  } else if (kind === "kitchen") {
    b.rect(x, y, TILE, TILE, (tx + ty) % 2 ? "#dedbd2" : "#ebe8e0");
  } else {
    b.rect(x, y, TILE, TILE, "#61758a");
    b.put(x + 4, y + 4, "#6b8095").put(x + 12, y + 12, "#6b8095");
  }
}

/** Floors and walls of the whole office, which never change for a given plan. */
export function drawSurfaces(o: Office): HTMLCanvasElement {
  const b = new PixelBuf(o.cols * TILE, o.rows * TILE);
  const wallH = WALL_ROWS * TILE;
  b.rect(0, 0, b.w, b.h, C.INK);
  b.rect(2, 0, b.w - 4, b.h - 2, C.SLATE_DARK);
  for (const room of o.rooms) {
    for (let tx = room.x; tx < room.x + room.w; tx++)
      for (let ty = WALL_ROWS; ty < o.rows - 1; ty++) floor(b, room.kind, tx * TILE, ty * TILE, tx, ty);
    const [face, shade, base] = WALLS[room.kind];
    const x = room.x * TILE;
    const w = room.w * TILE;
    b.rect(x, 0, w, 3, C.SLATE_DARK).rect(x, 3, w, wallH - 3, face);
    b.rect(x, wallH - 10, w, 1, shade).rect(x, wallH - 9, w, 6, shade).rect(x, wallH - 3, w, 3, base);
    b.rect(x, wallH, w, 3, "#00000022").rect(x, wallH, 2, (o.rows - 1) * TILE - wallH, "#00000018");
  }
  o.dividers.forEach((dx, i) => {
    const x = dx * TILE;
    const y = o.door.y * TILE;
    const h = o.door.h * TILE;
    b.rect(x, 0, TILE, b.h - TILE, C.SLATE_DARK).rect(x + 2, 0, TILE - 4, b.h - TILE, C.SLATE);
    // The door: each room's floor runs up to the middle of it.
    for (let ty = o.door.y; ty < o.door.y + o.door.h; ty++) {
      floor(b, o.rooms[i].kind, x, ty * TILE, dx, ty);
      b.ctx.save();
      b.ctx.beginPath();
      b.ctx.rect(x + 8, ty * TILE, 8, TILE);
      b.ctx.clip();
      floor(b, o.rooms[i + 1].kind, x, ty * TILE, dx, ty);
      b.ctx.restore();
    }
    b.rect(x, y - 4, TILE, 4, C.INK).rect(x, y + h, TILE, 3, C.INK);
  });
  return b.canvas;
}
