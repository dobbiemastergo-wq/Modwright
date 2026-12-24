import { expect, test } from "vitest";
import { stepText } from "./steps";

test("says that it's finishing up once every file is done", () => {
  expect(stepText({ done: 203, total: 204 })).toBe("203 of 204");
  expect(stepText({ done: 204, total: 204 })).toBe("finishing up");
});
