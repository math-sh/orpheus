import { describe, expect, it } from "vitest";
import { buildOffice, seatOrder } from "./layout";
import { findPath } from "./path";

const names = (n: number) => Array.from({ length: n }, (_, i) => `bot${String(i).padStart(2, "0")}`);

describe("seatOrder", () => {
  it("keeps everyone in place when a bot that sorts first joins", () => {
    expect(seatOrder(["bob", "cy"], ["cy", "bob", "ada"])).toEqual(["bob", "cy", "ada"]);
  });
  it("leaves a hole for a bot that left and gives it to the next one", () => {
    const without = seatOrder(["ada", "bob", "cy"], ["ada", "cy"]);
    expect(without).toEqual(["ada", null, "cy"]);
    expect(seatOrder(without, ["ada", "cy", "dee"])).toEqual(["ada", "dee", "cy"]);
  });
});

describe("buildOffice", () => {
  it("does not move a desk when another bot joins", () => {
    const before = buildOffice(names(6));
    const after = buildOffice(names(7));
    for (const n of names(6)) expect(after.desks[n]).toEqual(before.desks[n]);
  });

  it.each([1, 2, 6, 7, 13, 30])("seats %i bots, each on a tile of its own", (n) => {
    const o = buildOffice(names(n));
    const tiles = Object.values(o.desks).map((d) => `${d.tile.x},${d.tile.y}`);
    expect(new Set(tiles).size).toBe(n);
  });

  it.each([1, 7, 30])("with %i bots every desk reaches every spot", (n) => {
    const o = buildOffice(names(n));
    for (const desk of Object.values(o.desks))
      for (const spot of o.spots) expect(findPath(o, desk.tile, spot.tile), spot.id).not.toBeNull();
  });
});
