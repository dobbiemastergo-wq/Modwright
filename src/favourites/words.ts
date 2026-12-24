import type { Notice } from "../App";
import type { Item, Started } from "./api";

/** With more than this, the message would fill the window. */
const SHOWN = 4;

/** What to say about a new pack, with what couldn't be in it. */
export function startedNotice({ pack, left_out, notes }: Started): Notice {
  const text = [`${pack.name} was made.`];
  if (left_out.length) {
    const reasons = left_out
      .slice(0, SHOWN)
      // Most reasons already start with the name.
      .map(({ title, reason }) => (reason.startsWith(title) ? reason : `${title}: ${reason}`))
      .map((reason) => reason.replace(/[^.!?]$/, "$&."));
    const more = left_out.length - reasons.length;
    text.push("Left out:", ...reasons);
    if (more) text.push(`And ${more} more.`);
  }
  text.push(...notes);
  return { text: text.join(" "), stay: left_out.length > 0 || notes.length > 0 };
}

/** Says which favourites a new pack would get. `target` is such as "Fabric 1.21.1". */
export function fitWords(
  all: readonly Item[],
  fit: ReadonlySet<string> | null,
  target: string,
) {
  if (!fit) return "Checking which ones fit…";
  const not = all.filter((item) => !fit.has(item.project_id)).map((item) => item.title);
  if (not.length === 0) return `${all.length === 1 ? "It works" : `All ${all.length} work`} with ${target}`;
  if (not.length === all.length) return `None of them work with ${target}`;
  const names = not.length > SHOWN ? `${not.length} others` : not.join(", ");
  return `${all.length - not.length} of ${all.length} work with ${target}. Not ${names}.`;
}
