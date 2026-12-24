import { expect, test } from "vitest";
import { offer } from "./words";

const release = { id: "a", number: "2.0", minecraft: ["26.3"], is_release: true };
const alpha = { id: "b", number: "3.0-alpha.1", minecraft: ["26.4.1"], is_release: false };

test("says that a new version is out", () => {
  const { title, text } = offer("Sky", { versions: [release], best: "a" }, release);
  expect(title).toBe("Sky 2.0 is out");
  expect(text).toBe("Your worlds, your settings and the mods you added stay.");
});

test("says so when the only newer version is a test version", () => {
  const { title, text } = offer("Sky", { versions: [alpha], best: null }, alpha);
  expect(title).toBe("This modpack is up to date");
  expect(text).toContain("3.0-alpha.1 is a test version for Minecraft 26.4.1.");
});

test("says so when someone chooses a test version instead", () => {
  const { text } = offer("Sky", { versions: [alpha, release], best: "a" }, alpha);
  expect(text).toContain("is a test version");
});

test("offers nothing when there is nothing newer", () => {
  const { title, text } = offer("Sky", { versions: [], best: null });
  expect(title).toBe("This modpack is up to date");
  expect(text).toContain("friend");
});
