import type { Search, SearchedMod } from "./api";

export const names = (mods: SearchedMod[]) =>
  new Intl.ListFormat("en-GB", { type: "conjunction" }).format(mods.map((m) => m.title));

const mods = (n: number) => (n === 1 ? "1 mod" : `${n} mods`);

export function headline(search: Search) {
  switch (search.step) {
    case "halve":
      return `${mods(search.off.length)} of ${search.total} off for now`;
    case "without":
      return `It looks like ${names(search.found)}`;
    case "no_mods":
      return "One try without any mods";
    case "not_a_mod":
      return "It isn't one of your mods";
    case "found":
      if (search.found.length === 0) return "One of these mods is to blame";
      return search.sure
        ? `${names(search.found)} ${search.found.length === 1 ? "breaks" : "break"} this pack`
        : `It's probably ${names(search.found)}`;
  }
}

export function explanation(search: Search) {
  switch (search.step) {
    case "halve":
      return `${mods(search.possible)} could still be the cause. About ${
        search.left === 1 ? "1 more try" : `${search.left} more tries`
      }.`;
    case "without":
      return "Play once more without it, to be sure.";
    case "no_mods":
      return "This shows whether mods have anything to do with it.";
    case "not_a_mod":
      return "It also happens without any mods. Try other Java or memory settings, or update your graphics driver.";
    case "found":
      if (search.found.length === 0) return "The tries didn't show which one.";
      if (search.one_of.length > 0) return "One of the mods below causes trouble too.";
      return search.sure
        ? "The problem was gone without it."
        : "The last try couldn't show whether the problem was gone.";
  }
}
