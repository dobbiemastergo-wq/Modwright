const key = "last-pack";

/** Remembers which pack was opened last, so the library can show it first. */
export function rememberPack(id: string) {
  localStorage.setItem(key, id);
}

export function lastPack() {
  return localStorage.getItem(key);
}
