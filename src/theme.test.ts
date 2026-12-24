import { expect, test } from "vitest";
import { accentColours, colours, contrast, readLook } from "./theme";

const files = import.meta.glob<string>("./**/*.css", {
  query: "?raw",
  import: "default",
  eager: true,
});
const styles = files["./styles.css"];

function palette(start: string) {
  const block = styles.slice(styles.indexOf(start)).split("}")[0];
  return Object.fromEntries(
    [...block.matchAll(/--([\w-]+): (#[0-9a-f]{6});/g)].map(([, name, colour]) => [name, colour]),
  );
}
const dark = palette(":root {");
const themes = { dark, light: { ...dark, ...palette(':root[data-theme="light"] {') } };
const own = ["#000000", "#ffffff", "#808080", "#ff0000", "#0000ff", "#00ff00", "#777700", "#1a3040"];

for (const shown of ["dark", "light"] as const) {
  const theme = themes[shown];
  const backgrounds = [theme.back, theme.surface, theme.raised];

  test(`everything can be read in the ${shown} theme`, () => {
    for (const name of ["text", "muted", "safe", "careful", "danger", "mark"]) {
      for (const back of backgrounds) {
        expect(contrast(theme[name], back), `${name} on ${back}`).toBeGreaterThanOrEqual(4.5);
      }
    }
    expect(contrast(theme["on-danger"], theme.danger)).toBeGreaterThanOrEqual(4.5);
  });

  test(`any colour can be read in the ${shown} theme`, () => {
    for (const colour of [...colours.map((c) => c.colour), ...own]) {
      const { onAccent, mark } = accentColours(colour, backgrounds, shown);
      expect(contrast(onAccent, colour), `text on ${colour}`).toBeGreaterThanOrEqual(4.5);
      for (const back of backgrounds) {
        expect(contrast(mark, back), `${colour} on ${back}`).toBeGreaterThanOrEqual(4.5);
      }
    }
  });
}

test("the usual colour stays as it is in the dark theme", () => {
  const { back, surface, raised, accent } = themes.dark;
  expect(accentColours(accent, [back, surface, raised], "dark").mark).toBe(accent);
});

test("a saved look that makes no sense is the usual one", () => {
  const usual = { theme: "dark", colour: "#ffcf5a" };
  for (const saved of [null, "", "null", "5", '{"theme":"red","colour":"url(x)"}']) {
    expect(readLook(saved)).toMatchObject(usual);
  }
  expect(readLook('{"theme":"light","colour":"#7FB9FF"}')).toMatchObject({
    theme: "light",
    colour: "#7FB9FF",
  });
});

test("colours are only in the themes, so that every page follows them", () => {
  for (const [file, all] of Object.entries(files)) {
    const css = file === "./styles.css" ? all.slice(all.indexOf("* { box-sizing")) : all;
    expect(css.match(/#[0-9a-f]{3,8}\b|(rgb|hsl)a?\(/gi), file).toBeNull();
    // The accent can be too light or dark to be a line or text. That is what --mark is for.
    expect(
      css.match(/(?<![\w-])(color|stroke|fill|outline|border[\w-]*):[^;}]*--accent\)/g),
      file,
    ).toBeNull();
  }
});
