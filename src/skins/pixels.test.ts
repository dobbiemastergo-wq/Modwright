import { describe, expect, it } from "vitest";
import { layout, mirrored, near, SIZE, spotsOf } from "./layout";
import {
  apply,
  blank,
  type Brush,
  type Colour,
  colourAt,
  complete,
  person,
  type Pixels,
  withArms,
} from "./pixels";

const red: Colour = [255, 0, 0];
const at = (x: number, y: number) => y * SIZE + x;
const brush = (change: Partial<Brush>): Brush => ({
  tool: "draw",
  colour: red,
  size: 1,
  mirror: false,
  ...change,
});
const look = {
  skin: "#e8b48c",
  hair: "#5b3a29",
  eyes: "#2f6f7e",
  top: "#ffcf5a",
  bottom: "#33506b",
  shoes: "#1c2c3a",
};
const paint = (pixels: Pixels | undefined = blank(), index: number, change: Partial<Brush>) => {
  apply(pixels, "classic", index, brush(change), new Set());
  return pixels;
};
const painted = (pixels: Uint8ClampedArray) =>
  [...Array(SIZE * SIZE).keys()].filter((i) => pixels[i * 4 + 3]);

describe("layout", () => {
  it("gives every pixel to one place at most", () => {
    for (const arms of ["classic", "slim"] as const) {
      const area = layout(arms).flatMap((p) => p.faces).reduce((sum, f) => sum + f.w * f.h, 0);
      expect(spotsOf(arms).filter(Boolean)).toHaveLength(area);
    }
  });

  it("knows where the face and the back of the slim right arm are", () => {
    const face = spotsOf("classic")[at(8, 8)]!;
    expect([face.part.name, face.face.name, face.column, face.row]).toEqual(["head", "front", 0, 0]);
    const arm = spotsOf("slim")[at(51, 20)]!;
    expect([arm.part.name, arm.face.name]).toEqual(["rightArm", "back"]);
  });

  it("mirrors to the other side and back", () => {
    for (const arms of ["classic", "slim"] as const) {
      for (const spot of spotsOf(arms)) {
        if (spot) expect(mirrored(arms, mirrored(arms, spot))).toBe(spot);
      }
    }
    // The outside of the right arm's front edge is the outside of the left arm's.
    const spot = spotsOf("classic")[at(43, 20)]!;
    expect(mirrored("classic", spot).index).toBe(at(40, 52));
  });

  it("finds the neighbours around an edge", () => {
    // The top right of the face touches the left side of the head and the top.
    const around = near("classic", spotsOf("classic")[at(15, 8)]!, 1).map((s) => s.index);
    expect(around.sort()).toEqual(
      [at(15, 8), at(14, 8), at(15, 9), at(16, 8), at(15, 7)].sort(),
    );
  });
});

describe("importing", () => {
  it("fills in the left arm and leg of an old skin", () => {
    const old = new Uint8ClampedArray(64 * 32 * 4);
    old.set([1, 2, 3, 255], at(40, 20) * 4); // outside of the right arm, at the back
    const { pixels, arms } = complete(old, 64, 32);
    expect(arms).toBe("classic");
    expect(colourAt(pixels, at(43, 52))).toEqual([1, 2, 3]);
  });

  it("removes a solid hat from an old skin but keeps a real one", () => {
    const solid = new Uint8ClampedArray(64 * 32 * 4).fill(255);
    expect(colourAt(complete(solid, 64, 32).pixels, at(40, 8))).toBeNull();
    solid[at(41, 8) * 4 + 3] = 0;
    expect(colourAt(complete(solid, 64, 32).pixels, at(40, 8))).toEqual([255, 255, 255]);
  });

  it("recognises slim arms, and leaves no holes in the body", () => {
    const { pixels, arms } = complete(person(look, "slim"), 64, 64);
    expect(arms).toBe("slim");
    expect(complete(person(look, "classic"), 64, 64).arms).toBe("classic");
    pixels[at(8, 8) * 4 + 3] = 0;
    expect(colourAt(complete(pixels, 64, 64).pixels, at(8, 8))).not.toBeNull();
  });

  it("refuses other sizes", () => {
    expect(() => complete(new Uint8ClampedArray(), 128, 128)).toThrow("64 by 64");
  });
});

describe("arms", () => {
  it("widens slim arms without leaving gaps", () => {
    const wide = withArms(person(look, "slim"), "classic");
    for (const spot of spotsOf("classic")) {
      if (spot?.part.layer === "base") expect(colourAt(wide, spot.index)).not.toBeNull();
    }
  });

  it("gets the same skin back after classic, slim, classic", () => {
    const start = person(look, "classic");
    expect(withArms(withArms(start, "slim"), "classic")).toEqual(start);
  });
});

describe("painting", () => {
  it("draws with every size, also around edges", () => {
    expect(painted(paint(undefined, at(11, 11), {}))).toHaveLength(1);
    expect(painted(paint(undefined, at(11, 11), { size: 2 }))).toHaveLength(5);
    expect(painted(paint(undefined, at(11, 11), { size: 3 }))).toHaveLength(9);
    expect(painted(paint(undefined, at(15, 11), { size: 2 }))).toHaveLength(5);
  });

  it("draws on both sides with mirror on", () => {
    expect(painted(paint(undefined, at(8, 8), { mirror: true }))).toEqual([at(8, 8), at(15, 8)]);
  });

  it("fills the connected colour on one box only", () => {
    expect(painted(paint(undefined, at(8, 8), { tool: "fill" }))).toHaveLength(6 * 64);
    const pixels = person(look, "classic");
    paint(pixels, at(9, 12), { tool: "fill" }); // the white of one eye
    expect(colourAt(pixels, at(9, 12))).toEqual(red);
    expect(colourAt(pixels, at(14, 12))).toEqual([255, 255, 255]);
  });

  it("erases the outer layer but never the body", () => {
    const pixels = person(look, "classic");
    paint(pixels, at(8, 8), { tool: "erase" });
    expect(colourAt(pixels, at(8, 8))).not.toBeNull();
    paint(pixels, at(40, 8), {});
    paint(pixels, at(40, 8), { tool: "erase" });
    expect(colourAt(pixels, at(40, 8))).toBeNull();
  });

  it("shades a pixel once per stroke and leaves empty ones empty", () => {
    const pixels = paint(undefined, at(8, 8), { colour: [100, 100, 100] });
    const stroke = new Set<number>();
    const darken = brush({ tool: "darken" });
    expect(apply(pixels, "classic", at(8, 8), darken, stroke)).toBe(true);
    expect(apply(pixels, "classic", at(8, 8), darken, stroke)).toBe(false);
    expect(colourAt(pixels, at(8, 8))).toEqual([90, 90, 90]);
    expect(apply(pixels, "classic", at(40, 8), darken, stroke)).toBe(false);
  });
});
