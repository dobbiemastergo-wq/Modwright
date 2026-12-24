import type { ModSetting, SettingsFile } from "./api";

/** `renderDistance` and `render_distance` both read as "Render distance". */
export function readable(name: string) {
  const words = name
    .replace(/[_\-.]+/g, " ")
    .replace(/([a-z\d])([A-Z])/g, "$1 $2")
    .replace(/([A-Z]+)([A-Z][a-z])/g, "$1 $2")
    .trim()
    .split(/\s+/)
    // Short names in capitals, such as FPS, stay as they are.
    .map((word) => (/^[A-Z\d]{2,4}$/.test(word) ? word : word.toLowerCase()))
    .join(" ");
  return words ? words[0].toUpperCase() + words.slice(1) : name;
}

export const titleOf = (file: SettingsFile) => file.title ?? file.path.split("/").at(-1)!;

export interface Found {
  file: SettingsFile;
  /** The settings that match. Empty when only the file itself does. */
  settings: ModSetting[];
}

const wordsIn = (text: string) => text.toLowerCase().split(/\s+/).filter(Boolean);

/**
 * Finds files and settings with every word in them. "sodium fog" finds the fog
 * setting of Sodium, and "sodium" only its file.
 */
export function search(files: SettingsFile[], text: string): Found[] {
  const words = wordsIn(text);
  if (!words.length) return files.map((file) => ({ file, settings: [] }));
  const found: Found[] = [];
  for (const file of files) {
    const own = `${file.title ?? ""} ${file.path}`.toLowerCase();
    const left = words.filter((word) => !own.includes(word));
    const settings = left.length
      ? file.settings.filter((setting) => {
          const { name, about, value } = setting;
          const all = [...name, ...name.map(readable), about, value].join(" ").toLowerCase();
          return left.every((word) => all.includes(word));
        })
      : [];
    if (!left.length || settings.length) found.push({ file, settings });
  }
  return found;
}

/** Settings by the section they are in, in the order of the file. */
export function sections(settings: ModSetting[]) {
  const all = new Map<string, ModSetting[]>();
  for (const setting of settings) {
    const title = setting.name.slice(0, -1).map(readable).join(" › ");
    all.set(title, [...(all.get(title) ?? []), setting]);
  }
  return [...all];
}
