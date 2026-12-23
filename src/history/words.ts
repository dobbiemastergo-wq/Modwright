/** `23 December, 14:05`, with the year when it isn't this one. */
export function when(seconds: number, now = new Date()) {
  const date = new Date(seconds * 1000);
  return date.toLocaleString("en-GB", {
    day: "numeric",
    month: "long",
    year: date.getFullYear() === now.getFullYear() ? undefined : "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}

export function duration(seconds: number) {
  const minutes = Math.round(seconds / 60);
  if (minutes < 1) return "less than a minute";
  const count = (n: number, unit: string) => `${n} ${unit}${n === 1 ? "" : "s"}`;
  if (minutes < 60) return count(minutes, "minute");
  const hours = Math.floor(minutes / 60);
  // Nobody cares about the minutes after a whole day of playing.
  const rest = hours < 24 ? minutes % 60 : 0;
  return count(hours, "hour") + (rest ? ` and ${count(rest, "minute")}` : "");
}

export function size(bytes: number) {
  const mb = bytes / 1024 / 1024;
  if (mb < 1) return "less than 1 MB";
  return mb < 1024 ? `${Math.round(mb)} MB` : `${(mb / 1024).toFixed(1)} GB`;
}

/** What to call a log, which says when it was made in its file name. */
export function logTitle(name: string) {
  if (name === "latest.log") return "Last game";
  const match = /^(\d{4})-(\d\d)-(\d\d)-(\d+)\.log\.gz$/.exec(name);
  if (!match) return name;
  const [year, month, day, number] = match.slice(1).map(Number);
  const date = new Date(year, month - 1, day).toLocaleDateString("en-GB", {
    day: "numeric",
    month: "long",
    year: "numeric",
  });
  return `${date}, game ${number}`;
}
