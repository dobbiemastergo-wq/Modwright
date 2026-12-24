import { expect, test } from "vitest";
import type { ModSetting, SettingsFile } from "./api";
import { readable, search, sections } from "./find";

const setting = (name: string, about = ""): ModSetting => ({
  name: name.split("/"),
  kind: "switch",
  value: true,
  about,
  options: [],
  min: null,
  max: null,
  default: null,
});
const file = (path: string, title: string | null, settings: ModSetting[]): SettingsFile => ({
  path,
  title,
  icon_url: null,
  settings,
  more: false,
});

test("makes names readable", () => {
  expect(readable("renderDistance")).toBe("Render distance");
  expect(readable("show_FPS-counter")).toBe("Show FPS counter");
  expect(readable("useHUDScale")).toBe("Use HUD scale");
  expect(readable("_")).toBe("_");
});

test("searches in files and in their settings", () => {
  const sodium = file("sodium-options.json", "Sodium", [
    setting("quality/fogQuality"),
    setting("quality/clouds", "How the sky looks"),
  ]);
  const other = file("other.toml", null, [setting("fog")]);
  const find = (text: string) =>
    search([sodium, other], text).map((f) => [f.file.path, f.settings.map((s) => s.name.at(-1))]);
  expect(find("")).toEqual([
    ["sodium-options.json", []],
    ["other.toml", []],
  ]);
  expect(find("SODIUM")).toEqual([["sodium-options.json", []]]);
  expect(find("fog")).toEqual([
    ["sodium-options.json", ["fogQuality"]],
    ["other.toml", ["fog"]],
  ]);
  expect(find("sodium fog quality")).toEqual([["sodium-options.json", ["fogQuality"]]]);
  expect(find("sky")).toEqual([["sodium-options.json", ["clouds"]]]);
  expect(find("nothing")).toEqual([]);
});

test("keeps the settings of a section together", () => {
  const all = sections([setting("a"), setting("moreThings/b"), setting("c")]);
  expect(all.map(([title, list]) => [title, list.length])).toEqual([
    ["", 2],
    ["More things", 1],
  ]);
});
