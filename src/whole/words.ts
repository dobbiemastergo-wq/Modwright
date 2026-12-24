import type { NewerVersions, PackVersion } from "./api";

/** What the page says about a newer version of the modpack. */
export function offer(name: string, newer: NewerVersions | null, chosen?: PackVersion) {
  const stays = "Your worlds, your settings and the mods you added stay.";
  if (!newer) return { title: "Same pack as a friend", text: "" };
  // Without a best version there is nothing newer, or only test versions.
  const title = newer.best && chosen ? `${name} ${chosen.number} is out` : "This modpack is up to date";
  if (!chosen) return { title, text: "" };
  return { title, text: chosen.is_release ? stays : aboutTest(chosen) };
}

function aboutTest({ number, minecraft }: PackVersion) {
  return `${number} is a test version for Minecraft ${minecraft.join(", ")}. It isn't finished, so things can still break.`;
}
