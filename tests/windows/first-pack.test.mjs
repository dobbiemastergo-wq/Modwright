// Does what a new player does, in the real app with the real mod sites: install,
// make a pack, add a mod, play, stop, uninstall. Only the official launcher and
// the game itself are stand-ins, because those need a Minecraft account.
//
// It installs and uninstalls Modwright and writes to .minecraft, so it only runs
// on a build machine.

import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { after, before, test } from "node:test";
import { setTimeout as sleep } from "node:timers/promises";
import { chromium } from "playwright-core";

assert.ok(process.env.CI, "This test changes the PC it runs on. Run it on a build machine.");

const PORT = 9333;
const installed = join(process.env.LOCALAPPDATA, "Modwright");
const minecraft = join(process.env.APPDATA, ".minecraft");
const list = join(minecraft, "launcher_profiles.json");
const packs = join(homedir(), "Modwright", "packs");
const screenshots = "test-screenshots";

let app, browser, page, game;

async function until(what, check, seconds = 60) {
  for (let i = 0; i < seconds * 2; i++) {
    const value = await check();
    if (value) return value;
    await sleep(500);
  }
  assert.fail(`Waited ${seconds} seconds for ${what}`);
}

const button = (name) => page.getByRole("button", { name, exact: true });

before(async () => {
  assert.ok(!existsSync(minecraft), "expected a PC without the official launcher");
  mkdirSync(screenshots, { recursive: true });
  const folder = "target/release/bundle/nsis";
  const setup = readdirSync(folder).find((name) => name.endsWith("-setup.exe"));
  execFileSync(join(folder, setup), ["/S"]);
  app = spawn(join(installed, "modwright.exe"), {
    env: {
      ...process.env,
      WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${PORT}`,
    },
  });
  browser = await until("the app to open", () =>
    chromium.connectOverCDP(`http://127.0.0.1:${PORT}`).catch(() => null),
  );
  page = await until("the window", () => browser.contexts()[0]?.pages()[0]);
  page.setDefaultTimeout(60_000);
});

after(async () => {
  await page?.screenshot({ path: join(screenshots, "end.png") }).catch(() => {});
  game?.kill();
  await browser?.close();
  app?.kill();
});

test("a new player can make, play, stop and keep a pack", async (t) => {
  let id;

  await t.test("make a pack and add a mod", async () => {
    await button("New pack").click();
    await page.getByLabel("Name").fill("First pack");
    await page.getByLabel("Minecraft version").selectOption("1.21.1");
    await button("Create pack").click();
    await page.getByRole("searchbox").fill("Mod Menu");
    await button("Add Mod Menu").click();
    await page.getByText("Added Mod Menu", { exact: false }).waitFor();
    [id] = readdirSync(packs);
    const mods = readdirSync(join(packs, id, "files", "mods"));
    assert.ok(mods.some((name) => name.startsWith("modmenu")), mods.join());
    assert.ok(mods.some((name) => name.startsWith("fabric-api")), mods.join());
    await page.screenshot({ path: join(screenshots, "pack.png") });
  });

  await t.test("explain that the official launcher is missing", async () => {
    await button("Play").click();
    await page.getByText("The Minecraft Launcher isn't installed", { exact: false }).waitFor();
  });

  await t.test("hand the pack to the official launcher", async () => {
    mkdirSync(minecraft);
    writeFileSync(list, JSON.stringify({ profiles: {} }));
    await button("Play").click();
    await page.getByText("The Minecraft Launcher is opening", { exact: false }).waitFor();
    const entry = JSON.parse(readFileSync(list, "utf8")).profiles[`modwright-${id}`];
    assert.equal(entry.gameDir.toLowerCase(), join(packs, id, "files").toLowerCase());
    const version = entry.lastVersionId;
    assert.ok(existsSync(join(minecraft, "versions", version, `${version}.json`)));
  });

  await t.test("show Playing, and stop the game", async () => {
    const { gameDir } = JSON.parse(readFileSync(list, "utf8")).profiles[`modwright-${id}`];
    game = spawn("java", ["tests/windows/FakeGame.java", "--gameDir", gameDir]);
    const closed = new Promise((resolve) => game.once("exit", resolve));
    await page.getByText("Playing", { exact: true }).waitFor();
    await sleep(3000); // Its window opens a moment after the program starts.
    await page.screenshot({ path: join(screenshots, "playing.png") });
    await button("Stop").click();
    await button("Play").waitFor();
    assert.equal(await closed, 0, "the game closed by itself and wasn't killed");
  });

  await t.test("install a modpack from Modrinth", async () => {
    await button("Modwright").click();
    await button("Find packs").click();
    await page.getByLabel("Minecraft version").selectOption("1.21.1");
    await page.getByLabel("Search modpacks").fill("Fabulously Optimized");
    await button("Install Fabulously Optimized").waitFor();
    await page.screenshot({ path: join(screenshots, "find-packs.png") });
    await button("Install Fabulously Optimized").click();
    await page
      .getByText("Fabulously Optimized was added", { exact: false })
      .waitFor({ timeout: 180_000 });
    await page.screenshot({ path: join(screenshots, "modpack.png") });
  });

  await t.test("copy a pack from the Modrinth App", async () => {
    const theirs = join(process.env.APPDATA, "ModrinthApp");
    const world = join("saves", "World", "level.dat");
    mkdirSync(join(theirs, "profiles", "Mine", "saves", "World"), { recursive: true });
    writeFileSync(join(theirs, "profiles", "Mine", world), "my world");
    const db = new DatabaseSync(join(theirs, "app.db"));
    db.exec(`
      PRAGMA journal_mode = WAL;
      CREATE TABLE settings (id INTEGER, custom_dir TEXT);
      CREATE TABLE instances (id TEXT, path TEXT, applied_content_set_id TEXT, name TEXT, last_played INTEGER);
      CREATE TABLE instance_content_sets (id TEXT, game_version TEXT, loader TEXT, loader_version TEXT);
      INSERT INTO settings VALUES (0, NULL);
      INSERT INTO instances VALUES ('i', 'Mine', 's', 'My old pack', 1);
      INSERT INTO instance_content_sets VALUES ('s', '1.21.1', 'fabric', '0.16.14');
    `);
    // The database stays open here, as it does while the Modrinth App runs.
    await button("Modwright").click();
    await button("Find packs").click();
    await button("From the Modrinth App (1)").click();
    await page.screenshot({ path: join(screenshots, "modrinth-app.png") });
    await button("Copy My old pack").click();
    await page.getByText("My old pack was added", { exact: false }).waitFor();
    db.close();
    const copied = readdirSync(packs).map((pack) => join(packs, pack, "files", world));
    const [copy] = copied.filter((file) => existsSync(file));
    assert.equal(readFileSync(copy, "utf8"), "my world");
  });

  await t.test("uninstall, and keep the packs", async () => {
    await browser.close();
    app.kill();
    await sleep(2000);
    execFileSync(join(installed, "uninstall.exe"), ["/S"]);
    await until("the uninstall", () => !existsSync(join(installed, "modwright.exe")));
    assert.ok(existsSync(join(packs, id, "pack.json")));
  });
});
