import { expect, it } from "vitest";
import type { ModpackVersion } from "./api";
import { bestVersion } from "./pages";

it("picks the newest full release of a modpack", () => {
  const version = (id: string, version_type: string, ...game_versions: string[]) =>
    ({ id, version_type, game_versions }) as ModpackVersion;
  const all = [
    version("4", "beta", "26.4"),
    version("3", "release", "26.3"),
    version("2", "alpha", "1.21.1"),
    version("1", "release", "26.3", "26.2"),
  ];
  expect(bestVersion(all, null)?.id).toBe("3");
  expect(bestVersion(all, "26.2")?.id).toBe("1");
  expect(bestVersion(all, "1.21.1")?.id).toBe("2");
  expect(bestVersion(all, "1.7.10")).toBeNull();
});
