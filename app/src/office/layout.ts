// The office floor plan: three rooms side by side (work, kitchen, lounge), in tiles.

export const TILE = 16;

export type Dir = "down" | "up" | "left" | "right";
export type RoomKind = "work" | "kitchen" | "lounge";
export type SpotKind = "coffee" | "water" | "kitchen-seat" | "sofa" | "window" | "shelf";

export interface Tile {
  x: number;
  y: number;
}

export interface Room {
  kind: RoomKind;
  /** First column of floor and how many columns, walls excluded. */
  x: number;
  w: number;
}

export type FurnitureKind =
  | "desk" | "chair" | "coffee" | "water" | "counter" | "table" | "stool"
  | "sofa" | "plant" | "shelf" | "coffee-table" | "fridge" | "lamp" | "pingpong" | "rug"
  | "window" | "whiteboard" | "poster" | "painting" | "clock";

export interface Furniture {
  kind: FurnitureKind;
  /** Top-left tile of the footprint; wall items only use `x`. */
  x: number;
  y: number;
  w: number;
  h: number;
  /** Whose desk this is. */
  owner?: string;
}

export interface Seat {
  tile: Tile;
  dir: Dir;
}

export interface Spot extends Seat {
  id: string;
  kind: SpotKind;
}

export interface Office {
  cols: number;
  rows: number;
  rooms: Room[];
  /** Columns of the walls between rooms, and the rows left open as doors. */
  dividers: number[];
  door: { y: number; h: number };
  walkable: boolean[];
  furniture: Furniture[];
  wallItems: Furniture[];
  /** Where each bot works, by name. */
  desks: Record<string, Seat>;
  spots: Spot[];
}

/**
 * Who sits where. A bot keeps its place for as long as it exists: newcomers take
 * the first place left empty by someone who is gone, or go to the end.
 */
export function seatOrder(saved: (string | null)[], names: string[]): (string | null)[] {
  const out = saved.map((n) => (n !== null && names.includes(n) ? n : null));
  for (const name of [...names].sort()) {
    if (out.includes(name)) continue;
    const hole = out.indexOf(null);
    if (hole >= 0) out[hole] = name;
    else out.push(name);
  }
  while (out.length && out[out.length - 1] === null) out.pop();
  return out;
}

/** Wall rows at the top; the floor starts below them. */
export const WALL_ROWS = 2;
/** Desks come in blocks of 3 by 3, filled row by row, so a new one never moves the others. */
const PER_ROW = 3;
const PER_BLOCK = 9;
const BLOCK_W = 9;
const FLOOR_ROWS = 13;
const KITCHEN_W = 9;
const LOUNGE_W = 10;

export function buildOffice(order: (string | null)[]): Office {
  const count = Math.max(6, Math.ceil(order.length / PER_ROW) * PER_ROW);
  const blocks = Math.ceil(count / PER_BLOCK);
  const workW = blocks * BLOCK_W + 2;
  const rows = WALL_ROWS + FLOOR_ROWS + 1;

  const rooms: Room[] = [];
  let x = 1;
  for (const [kind, w] of [["work", workW], ["kitchen", KITCHEN_W], ["lounge", LOUNGE_W]] as const) {
    rooms.push({ kind, x, w });
    x += w + 1;
  }
  const cols = x;
  const dividers = [rooms[1].x - 1, rooms[2].x - 1];
  const door = { y: rows - 5, h: 3 };

  const walkable = new Array<boolean>(cols * rows).fill(false);
  for (const r of rooms)
    for (let ty = WALL_ROWS; ty < rows - 1; ty++)
      for (let tx = r.x; tx < r.x + r.w; tx++) walkable[ty * cols + tx] = true;
  for (const dx of dividers)
    for (let ty = door.y; ty < door.y + door.h; ty++) walkable[ty * cols + dx] = true;

  const furniture: Furniture[] = [];
  const wallItems: Furniture[] = [];
  const spots: Spot[] = [];
  const desks: Record<string, Seat> = {};
  const put = (kind: FurnitureKind, fx: number, fy: number, w = 1, h = 1, solid = true, owner?: string) => {
    furniture.push({ kind, x: fx, y: fy, w, h, owner });
    if (solid)
      for (let ty = fy; ty < fy + h; ty++)
        for (let tx = fx; tx < fx + w; tx++) walkable[ty * cols + tx] = false;
  };
  const wall = (kind: FurnitureKind, wx: number, w: number) => wallItems.push({ kind, x: wx, y: 0, w, h: WALL_ROWS });
  const spot = (kind: SpotKind, tx: number, ty: number, dir: Dir) =>
    spots.push({ id: `${kind}:${tx},${ty}`, kind, tile: { x: tx, y: ty }, dir });

  const top = WALL_ROWS;
  const [work, kitchen, lounge] = rooms;

  put("rug", work.x + 1, top + 1, workW - 2, 11, false);
  for (let slot = 0; slot < count; slot++) {
    const inBlock = slot % PER_BLOCK;
    const dx = work.x + 2 + Math.floor(slot / PER_BLOCK) * BLOCK_W + (inBlock % PER_ROW) * 3;
    const dy = top + 2 + Math.floor(inBlock / PER_ROW) * 4;
    const owner = order[slot] ?? undefined;
    put("desk", dx, dy, 2, 1, true, owner);
    put("chair", dx, dy - 1, 1, 1, false);
    if (owner) desks[owner] = { tile: { x: dx, y: dy - 1 }, dir: "down" };
  }
  wall("whiteboard", work.x + 3, 4);
  wall("poster", work.x + 1, 1);
  for (let wx = work.x + 8; wx + 2 <= work.x + workW; wx += 5) wall("window", wx, 2);
  put("plant", work.x, rows - 2);
  put("plant", work.x + workW - 1, top);

  const k = kitchen.x;
  put("fridge", k, top);
  put("counter", k + 1, top, 3, 1);
  put("coffee", k + 4, top);
  spot("coffee", k + 4, top + 1, "up");
  put("water", k + 6, top);
  spot("water", k + 6, top + 1, "up");
  wall("clock", k + 5, 1);
  wall("painting", k + 7, 2);
  put("rug", k + 1, top + 4, 7, 6, false);
  put("table", k + 3, top + 6, 3, 2);
  for (let i = 0; i < 3; i++) {
    put("stool", k + 3 + i, top + 5, 1, 1, false);
    spot("kitchen-seat", k + 3 + i, top + 5, "down");
    put("stool", k + 3 + i, top + 8, 1, 1, false);
    spot("kitchen-seat", k + 3 + i, top + 8, "up");
  }
  put("plant", k + 8, rows - 2);

  const l = lounge.x;
  put("shelf", l, top, 2, 1);
  spot("shelf", l, top + 1, "up");
  put("lamp", l + 2, top);
  wall("painting", l + 4, 2);
  wall("window", l + 8, 2);
  spot("window", l + 8, top, "up");
  spot("window", l + 9, top, "up");
  put("rug", l + 2, top + 1, 6, 5, false);
  put("sofa", l + 3, top + 1, 4, 1);
  for (let i = 0; i < 4; i++) spot("sofa", l + 3 + i, top + 1, "down");
  put("coffee-table", l + 3, top + 4, 4, 1);
  put("pingpong", l + 3, top + 8, 4, 2);
  put("plant", l + 9, rows - 2);
  put("plant", l, top + 6);

  return { cols, rows, rooms, dividers, door, walkable, furniture, wallItems, desks, spots };
}
