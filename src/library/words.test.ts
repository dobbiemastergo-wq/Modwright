import { expect, test } from "vitest";
import { whatGoes } from "./words";

test("says which worlds go along with a pack", () => {
  expect(whatGoes(0)).toBe("The whole pack moves to the Recycle Bin.");
  expect(whatGoes(1)).toBe("The whole pack moves to the Recycle Bin, with the world in it.");
  expect(whatGoes(3)).toBe("The whole pack moves to the Recycle Bin, with the 3 worlds in it.");
  expect(whatGoes(undefined)).toContain("any worlds");
});
