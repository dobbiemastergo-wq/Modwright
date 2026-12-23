export interface Line {
  text: string;
  level: "error" | "warning" | "normal";
}

/** `[12:00:00] [Render thread/WARN]`, also with a date or more in between. */
const START = /^\[[^\]]*\d\d:\d\d:\d\d[^\]]*\] \[[^\]]*\/([A-Z]+)\]/;

/** Splits a log into lines and works out how serious each one is. */
export function read(text: string): Line[] {
  let level: Line["level"] = "normal";
  return text.replace(/\r?\n$/, "").split(/\r?\n/).map((line) => {
    const found = START.exec(line)?.[1];
    // Lines without a start, such as those under an error, belong to the one above.
    if (found) {
      level =
        found === "ERROR" || found === "FATAL" ? "error" : found === "WARN" ? "warning" : "normal";
    }
    return { text: line, level };
  });
}
