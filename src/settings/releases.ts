/** The texts about each version, by the path of their file. */
export function newestFirst(files: Record<string, string>) {
  return Object.entries(files)
    .map(([path, text]) => ({ version: path.replace(/^.*\/|\.md$/g, ""), text: text.trim() }))
    .sort((a, b) => b.version.localeCompare(a.version, "en", { numeric: true }));
}
