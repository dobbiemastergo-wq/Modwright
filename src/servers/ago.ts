const units = [
  ["year", 365 * 24 * 60 * 60],
  ["month", 30 * 24 * 60 * 60],
  ["week", 7 * 24 * 60 * 60],
  ["day", 24 * 60 * 60],
  ["hour", 60 * 60],
  ["minute", 60],
] as const;

const format = new Intl.RelativeTimeFormat("en", { numeric: "always" });

/** Such as "3 days ago". Both times are in seconds since 1970. */
export function ago(time: number, now = Date.now() / 1000) {
  const passed = now - time;
  const unit = units.find(([, seconds]) => passed >= seconds);
  return unit ? format.format(-Math.floor(passed / unit[1]), unit[0]) : "just now";
}
