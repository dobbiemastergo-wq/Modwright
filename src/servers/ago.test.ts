import { expect, test } from "vitest";
import { ago } from "./ago";

test("says how long ago something was", () => {
  const now = 1_800_000_000;
  const hour = 3600;
  expect(ago(now, now)).toBe("just now");
  expect(ago(now + 5, now)).toBe("just now");
  expect(ago(now - 60, now)).toBe("1 minute ago");
  expect(ago(now - 5 * hour, now)).toBe("5 hours ago");
  expect(ago(now - 47 * hour, now)).toBe("1 day ago");
  expect(ago(now - 15 * 24 * hour, now)).toBe("2 weeks ago");
  expect(ago(now - 800 * 24 * hour, now)).toBe("2 years ago");
});
