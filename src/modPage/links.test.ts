import { expect, it } from "vitest";
import type { ProjectPage } from "./api";
import { anchorOf, linkAddress, linksOf, modrinthProject } from "./links";

it("follows links to files next to the text to the source code", () => {
  const source = "https://github.com/someone/fast-mod/";
  expect(linkAddress("LICENSE", source)).toBe(
    "https://github.com/someone/fast-mod/blob/HEAD/LICENSE",
  );
  expect(linkAddress("./docs/a.md", source)).toBe(
    "https://github.com/someone/fast-mod/blob/HEAD/docs/a.md",
  );
  expect(linkAddress("LICENSE", null)).toBeNull();
  expect(linkAddress("LICENSE", "https://github.com.evil.example/a/b")).toBeNull();
  expect(linkAddress("/mod/sodium", source)).toBe("https://modrinth.com/mod/sodium");
  expect(linkAddress("https://example.com/a", source)).toBe("https://example.com/a");
  expect(linkAddress("javascript:alert(1)", source)).toBeNull();
});

it("knows which links are pages of mods", () => {
  expect(modrinthProject("https://modrinth.com/mod/sodium")).toBe("sodium");
  expect(modrinthProject("https://www.modrinth.com/shader/bsl-shaders/")).toBe("bsl-shaders");
  for (const other of [
    "https://modrinth.com/mod/sodium/versions",
    "https://modrinth.com/modpack/fabulously-optimized",
    "https://modrinth.com/user/jellysquid3",
    "https://modrinth.com.evil.example/mod/sodium",
    "http://example.com/mod/sodium",
  ]) {
    expect(modrinthProject(other)).toBeNull();
  }
});

it("names headings like GitHub does", () => {
  expect(anchorOf("What's new? (1.21)")).toBe("whats-new-121");
  expect(anchorOf(" Problems ")).toBe("problems");
});

it("lists every link that goes to a website", () => {
  const page = {
    source_url: "https://github.com/a/b",
    issues_url: null,
    wiki_url: "",
    discord_url: "https://discord.gg/x",
    donations: [
      { id: "ko-fi", url: "https://ko-fi.com/a" },
      { id: "other", url: "https://example.com/give" },
      { id: "paypal", url: "javascript:alert(1)" },
    ],
  } as unknown as ProjectPage;
  expect(linksOf("abc", page).map((l) => l.name)).toEqual([
    "Modrinth",
    "Source code",
    "Discord",
    "Support on Ko-fi",
    "Donate",
  ]);
});
