import { expect, test } from "vitest";
import { fromHsv, toHsv } from "./colour";

test("colours survive the trip to hue, saturation and brightness and back", () => {
  for (const hex of ["#000000", "#ffffff", "#808080", "#ff0000", "#00ff00", "#0000ff", "#ffcf5a", "#f79bdc", "#2a1e00"]) {
    expect(fromHsv(toHsv(hex))).toBe(hex);
  }
  expect(toHsv("#ff0000")).toEqual([0, 1, 1]);
  expect(fromHsv([360, 1, 1])).toBe("#ff0000");
});
