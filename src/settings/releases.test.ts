import { expect, it } from "vitest";
import { newestFirst } from "./releases";

it("puts the newest version first", () => {
  const files = { "../../notes/0.2.0.md": "two\n", "../../notes/0.10.0.md": "ten", "../../notes/0.1.0.md": "" };
  expect(newestFirst(files).map((r) => r.version)).toEqual(["0.10.0", "0.2.0", "0.1.0"]);
  expect(newestFirst(files)[1].text).toBe("two");
});
