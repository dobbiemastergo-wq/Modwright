import { expect, test } from "vitest";
import { read } from "./lines";
import { duration, logTitle, size, when } from "./words";

test("knows which lines of a log are problems", () => {
  const log = [
    "[12:00:00] [main/INFO]: Loading",
    "[12:00:01] [Render thread/ERROR]: Oops",
    "java.lang.Error: no",
    "\tat a.B.c(B.java:1)",
    "[12:00:02] [main/WARN]: Careful",
    "[23Dec2026 12:00:03.123] [main/FATAL] [net.neoforged.fml/LOADING]: Bad",
    "[12:00:04] [Worker-1/INFO] (Sodium) Fine",
    "",
  ].join("\r\n");
  expect(read(log).map((l) => l.level)).toEqual([
    ...["normal", "error", "error", "error", "warning", "error", "normal"],
  ]);
  expect(read(log)[2].text).toBe("java.lang.Error: no");
});

test("says things the way people do", () => {
  expect(duration(20)).toBe("less than a minute");
  expect(duration(60)).toBe("1 minute");
  expect(duration(3600)).toBe("1 hour");
  expect(duration(2 * 3600 + 5 * 60)).toBe("2 hours and 5 minutes");
  expect(duration(30 * 3600 + 5 * 60)).toBe("30 hours");
  expect(size(10)).toBe("less than 1 MB");
  expect(size(45 * 1024 * 1024)).toBe("45 MB");
  expect(size(1.5 * 1024 ** 3)).toBe("1.5 GB");
  expect(logTitle("latest.log")).toBe("Last game");
  expect(logTitle("2026-12-03-2.log.gz")).toBe("3 December 2026, game 2");
  expect(logTitle("else.log.gz")).toBe("else.log.gz");
  const then = new Date(2025, 11, 3, 14, 5).getTime() / 1000;
  expect(when(then, new Date(2025, 11, 4))).not.toContain("2025");
  expect(when(then, new Date(2026, 1, 1))).toContain("2025");
});
