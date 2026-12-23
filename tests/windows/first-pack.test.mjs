// Does what a new player does, in the real app with the real services: install,
// make a pack, add a mod, play, stop, copy and paint a skin, uninstall. Only the
// official launcher and the game itself are stand-ins, because those need a
// Minecraft account.
//
// It installs and uninstalls Modwright and writes to .minecraft, so it only runs
// on a build machine.

import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { setTimeout as sleep } from "node:timers/promises";
import { chromium } from "playwright-core";

assert.ok(process.env.CI, "This test changes the PC it runs on. Run it on a build machine.");

const PORT = 9333;
const installed = join(process.env.LOCALAPPDATA, "Modwright");
const minecraft = join(process.env.APPDATA, ".minecraft");
const list = join(minecraft, "launcher_profiles.json");
const packs = join(homedir(), "Modwright", "packs");
const skins = join(homedir(), "Modwright", "skins");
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

  await t.test("update an old mod, see a crash, and undo it", async () => {
    // Swaps Mod Menu for the first version that was made for this Minecraft.
    const query = new URLSearchParams({ loaders: '["fabric"]', game_versions: '["1.21.1"]' });
    const answer = await fetch(`https://api.modrinth.com/v2/project/modmenu/version?${query}`);
    const old = (await answer.json()).at(-1);
    const file = old.files.find((f) => f.primary) ?? old.files[0];
    const folder = join(packs, id);
    const mods = join(folder, "files", "mods");
    const saved = JSON.parse(readFileSync(join(folder, "pack.json"), "utf8"));
    const entry = saved.files.find((f) => f.title === "Mod Menu");
    const newest = entry.path.replace("mods/", "");
    rmSync(join(mods, newest));
    const jar = await fetch(file.url);
    writeFileSync(join(mods, file.filename), Buffer.from(await jar.arrayBuffer()));
    Object.assign(entry, {
      path: `mods/${file.filename}`,
      version_number: old.version_number,
      version_id: old.id,
      url: file.url,
      sha1: file.hashes.sha1,
      sha512: file.hashes.sha512,
      size: file.size,
      dependencies: old.dependencies,
    });
    writeFileSync(join(folder, "pack.json"), JSON.stringify(saved));

    await button("Updates").click();
    await button("Check for updates").click();
    await page.getByLabel("Update Mod Menu").check();
    await page.screenshot({ path: join(screenshots, "updates.png") });
    await page.getByRole("button", { name: /^Update \d+ selected$/ }).click();
    await page.getByText("Before updating Mod Menu").waitFor();
    assert.ok(existsSync(join(mods, newest)));
    assert.ok(!existsSync(join(mods, file.filename)));

    mkdirSync(join(folder, "files", "logs"), { recursive: true });
    writeFileSync(
      join(folder, "files", "logs", "latest.log"),
      "Could not execute entrypoint stage 'client' due to errors, provided by 'modmenu' at 'x'!",
    );
    await page.evaluate(() => window.dispatchEvent(new Event("focus")));
    await page.getByText("The most likely cause is Mod Menu").waitFor();
    await page.screenshot({ path: join(screenshots, "crash.png") });
    await button("Undo that update").click();
    await page.getByRole("dialog").getByRole("button", { name: "Go back" }).click();
    await page.getByText("Before going back to a backup").waitFor();
    assert.ok(existsSync(join(mods, file.filename)));
    assert.ok(!existsSync(join(mods, newest)));
  });

  await t.test("copy a player's skin and paint on it", async () => {
    await button("Skins").click();
    await button("Copy a player").first().click();
    await page.getByLabel("Player name").fill("jeb_");
    await button("Copy skin").click();
    await button("Paint").waitFor();
    await page.screenshot({ path: join(screenshots, "skins.png") });
    const [skin] = readdirSync(skins);
    const image = join(skins, skin, "skin.png");
    const before = readFileSync(image);
    await button("Paint").click();
    const player = await page.locator(".model canvas").boundingBox();
    await page.mouse.click(player.x + player.width / 2, player.y + player.height / 2);
    await page.getByText("Saved", { exact: true }).waitFor();
    assert.notDeepEqual(readFileSync(image), before);
    await page.screenshot({ path: join(screenshots, "skin-editor.png") });
  });

  await t.test("uninstall, and keep the packs and skins", async () => {
    await browser.close();
    app.kill();
    await sleep(2000);
    execFileSync(join(installed, "uninstall.exe"), ["/S"]);
    await until("the uninstall", () => !existsSync(join(installed, "modwright.exe")));
    assert.ok(existsSync(join(packs, id, "pack.json")));
    assert.equal(readdirSync(skins).length, 1);
  });
});
