/** The words in a text that is searched for. */
const words = (text: string) => text.toLowerCase().split(/\s+/).filter(Boolean);

/**
 * What has every word somewhere in its text. What starts with the search comes
 * first, then what has a word that does.
 */
export function find<T>(all: readonly T[], search: string, textOf: (one: T) => string) {
  const wanted = words(search);
  const rank = (text: string) => {
    const has = words(text);
    if (text.toLowerCase().startsWith(wanted.join(" "))) return 0;
    return wanted.every((w) => has.some((h) => h.startsWith(w))) ? 1 : 2;
  };
  return all
    .map((one) => ({ one, text: textOf(one) }))
    .filter(({ text }) => wanted.every((w) => text.toLowerCase().includes(w)))
    .map(({ one, text }) => ({ one, rank: rank(text) }))
    .sort((a, b) => a.rank - b.rank)
    .map(({ one }) => one);
}

/** Whether this is the address of a collection. The app itself reads it further. */
export const isCollection = (text: string) =>
  /^\s*(https:\/\/)?(www\.)?modrinth\.com\/collection\/\w+/i.test(text);
