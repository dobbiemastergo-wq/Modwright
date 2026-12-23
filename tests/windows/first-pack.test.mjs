// Does what a new player does, in the real app with the real services: install,
// make and share a pack, play, stop, update, undo, make skins, install a newer
// setup over it, uninstall. Only the official launcher and the game itself are
// stand-ins, because those need a Minecraft account.
//
// It installs and uninstalls Modwright and writes to .minecraft, so it only runs
// on a build machine.

import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  renameSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { homedir, tmpdir } from "node:os";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { after, before, test } from "node:test";
import { setTimeout as sleep } from "node:timers/promises";
import { chromium } from "playwright-core";

assert.ok(process.env.CI, "This test changes the PC it runs on. Run it on a build machine.");

const PORT = 9333;
const POLICY = "HKLM\\Software\\Policies\\Microsoft\\Edge\\WebView2\\AdditionalBrowserArguments";
const installed = join(process.env.LOCALAPPDATA, "Modwright");
const minecraft = join(process.env.APPDATA, ".minecraft");
const list = join(minecraft, "launcher_profiles.json");
const packs = join(homedir(), "Modwright", "packs");
const skins = join(homedir(), "Modwright", "skins");
const screenshots = "test-screenshots";
const shared = mkdtempSync(join(tmpdir(), "modwright-"));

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

const modsIn = (pack) => readdirSync(join(packs, pack, "files", "mods")).sort();
const entries = () => JSON.parse(readFileSync(list, "utf8")).profiles;

/** Answers the Windows file picker that the last click opened. */
function chooseFile(path) {
  const script = join("tests", "windows", "choose-file.ps1");
  execFileSync("powershell", ["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", script, path], {
    stdio: "inherit",
  });
}

function install() {
  const folder = "target/release/bundle/nsis";
  const setup = readdirSync(folder).find((name) => name.endsWith("-setup.exe"));
  execFileSync(join(folder, setup), ["/S"]);
}

async function open() {
  // Lets the test control the window. Build machines run everything as an
  // administrator, and then WebView2 ignores the environment variable for this.
  execFileSync("reg", [
    ...["add", POLICY, "/v", "modwright.exe", "/f"],
    ...["/d", `--remote-debugging-port=${PORT}`],
  ]);
  app = spawn(join(installed, "modwright.exe"));
  browser = await until("the app to open", () =>
    chromium.connectOverCDP(`http://127.0.0.1:${PORT}`).catch(() => null),
  );
  page = await until("the window", () => browser.contexts()[0]?.pages()[0]);
  page.setDefaultTimeout(60_000);
}

async function close() {
  await browser.close();
  app.kill();
  await sleep(2000);
}

before(async () => {
  assert.ok(!existsSync(minecraft), "expected a PC without the official launcher");
  mkdirSync(screenshots, { recursive: true });
  install();
  await open();
});

after(async () => {
  await page?.screenshot({ path: join(screenshots, "end.png") }).catch(() => {});
  game?.kill();
  await browser?.close();
  app?.kill();
  execFileSync("reg", ["delete", POLICY, "/v", "modwright.exe", "/f"]);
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

  await t.test("remove a mod in the search results, and add it again", async () => {
    const before = modsIn(id);
    await button("Remove Mod Menu").click();
    await page.getByRole("dialog").getByRole("button", { name: "Remove" }).click();
    await button("Add Mod Menu").waitFor();
    assert.deepEqual(modsIn(id), before.filter((name) => !name.startsWith("modmenu")));

    // Adding a mod must not move the list, not even for a moment.
    await page.evaluate(() => {
      const list = document.querySelector(".list");
      const tops = (window.listTops = new Set());
      const look = () => {
        tops.add(list.getBoundingClientRect().top + window.scrollY);
        requestAnimationFrame(look);
      };
      look();
    });
    await button("Add Mod Menu").click();
    await button("Remove Mod Menu").waitFor();
    assert.equal(await page.evaluate(() => window.listTops.size), 1);
    assert.deepEqual(modsIn(id), before);
  });

  await t.test("add a resource pack, and a shader with Iris", async () => {
    const files = (folder) => readdirSync(join(packs, id, "files", folder));
    await button("Resource packs").click();
    await page.getByRole("searchbox").fill("Faithful 32x");
    await button("Add Faithful 32x").click();
    await button("Remove Faithful 32x").waitFor();
    assert.equal(files("resourcepacks").length, 1);

    await button("Shaders").click();
    await page.getByRole("searchbox").fill("BSL Shaders");
    await button("Add BSL Shaders").click();
    await page.getByRole("heading", { name: /^Add Iris/ }).waitFor();
    await page.screenshot({ path: join(screenshots, "shader-question.png") });
    await button("Add both").click();
    await button("Remove BSL Shaders").waitFor();
    assert.equal(files("shaderpacks").length, 1);
    assert.ok(modsIn(id).some((name) => name.startsWith("iris")), modsIn(id).join());
  });

  await t.test("switch a mod off with what needs it, and on again", async () => {
    const before = modsIn(id);
    const use = (name) => page.getByRole("switch", { name: `Use ${name}`, exact: true });
    await page.getByRole("button", { name: /^In this pack/ }).click();
    await use("Fabric API").click();
    await page.getByRole("dialog").getByRole("button", { name: /^Switch \d+ off$/ }).click();
    await until("the mods to be off", () => modsIn(id).some((m) => /^modmenu.*disabled$/.test(m)));
    assert.ok(modsIn(id).some((m) => /^fabric-api.*disabled$/.test(m)));
    await page.screenshot({ path: join(screenshots, "switched-off.png"), fullPage: true });

    await use("Mod Menu").click();
    await page.getByText("was switched on too", { exact: false }).waitFor();
    for (const name of ["BSL Shaders", "Iris Shaders", "Sodium"]) {
      const it = use(name);
      if ((await it.count()) && !(await it.isChecked())) {
        await it.click();
        await page.locator(`[role=switch][aria-label="Use ${name}"]:checked`).waitFor();
      }
    }
    assert.deepEqual(modsIn(id), before);
  });

  await t.test("read about a mod, choose an older version, and keep it", async () => {
    const before = modsIn(id);
    await button("About Mod Menu").click();
    await page.getByRole("heading", { name: "Mod Menu", level: 1 }).waitFor();
    await until("the description", async () => {
      const text = await page.locator(".rich-text").first().textContent().catch(() => "");
      return text.length > 200;
    });
    await page.screenshot({ path: join(screenshots, "mod-page.png") });
    await button("Versions and changes").click();
    await page.getByText("In your pack", { exact: true }).waitFor();
    const rows = page.locator(".versions > li");
    const names = await rows.locator("strong").allTextContents();
    const now = await rows
      .filter({ has: page.getByText("In your pack", { exact: true }) })
      .locator("strong")
      .textContent();
    const older = names[names.indexOf(now) + 1];
    assert.ok(older, names.join());

    const install = async (name) => {
      await button(`Install ${name}`).click();
      const anyway = button("Install anyway");
      const done = page.getByText(`Mod Menu is now version ${name}`, { exact: false });
      await anyway.or(done).first().waitFor();
      if (await anyway.isVisible()) await anyway.click();
      await done.waitFor();
    };
    await install(older);
    assert.notDeepEqual(modsIn(id), before);
    await page.screenshot({ path: join(screenshots, "mod-versions.png") });

    const hold = page.getByRole("switch", { name: "Don't update this mod" });
    const saved = () =>
      JSON.parse(readFileSync(join(packs, id, "pack.json"), "utf8")).files.find(
        (f) => f.title === "Mod Menu",
      );
    await hold.click();
    await until("the choice to be saved", () => saved().pinned);
    await button("First pack").click();
    await button("Updates").click();
    await button("Check for updates").click();
    await page.getByText(/Modwright won't update$/).click();
    await page.getByText("Mod Menu: You chose not to update it").waitFor();
    assert.equal(await page.getByLabel("Update Mod Menu").count(), 0);

    await page.getByRole("button", { name: /^In this pack/ }).click();
    await button("About Mod Menu").click();
    await hold.click();
    await until("the choice to be saved", () => !saved().pinned);
    await button("Versions and changes").click();
    await install(now);
    assert.deepEqual(modsIn(id), before);
    await button("First pack").click();
  });

  await t.test("export the pack, import it as a friend would, and delete that one", async () => {
    const file = join(shared, "First pack.mrpack");
    await button("Export").click();
    await button("Modrinth pack").click();
    chooseFile(file);
    await page.getByText("First pack was exported").waitFor();
    assert.ok(existsSync(file));

    await button("Your packs").click();
    await button("Import a pack").click();
    chooseFile(file);
    await page.getByText("First pack was imported").waitFor();
    const copy = readdirSync(packs).find((name) => name !== id);
    assert.deepEqual(modsIn(copy), modsIn(id));
    await page.screenshot({ path: join(screenshots, "imported.png") });

    await button("Delete").click();
    await button("Delete pack").click();
    await button("Import a pack").waitFor();
    await until("the copy to be deleted", () => !existsSync(join(packs, copy)));
    assert.ok(existsSync(join(packs, id, "pack.json")));
    await button("Open pack").click();
  });

  await t.test("share the pack with a code, and add it as a friend would", async () => {
    await button("Share").click();
    const code = await page.getByRole("textbox", { name: "Code", exact: true }).inputValue();
    await button("Copy code").click();
    await button("Copied").waitFor();
    await page.screenshot({ path: join(screenshots, "share.png") });
    const clipboard = execFileSync("powershell", ["-NoProfile", "-Command", "Get-Clipboard -Raw"]);
    assert.equal(clipboard.toString().trim(), code);
    // The message about the last deleted or imported pack has a Close button too.
    await page.getByRole("dialog").getByRole("button", { name: "Close" }).click();

    await button("Your packs").click();
    await button("Use a code").click();
    await page.getByRole("textbox", { name: "Code", exact: true }).fill(`here it is: ${code}`);
    await page.getByRole("dialog").getByText("Mod Menu", { exact: true }).waitFor();
    await page.screenshot({ path: join(screenshots, "use-code.png") });
    await button("Add pack").click();
    await page.getByText("First pack was added", { exact: false }).waitFor();
    const copy = readdirSync(packs).find((name) => name !== id);
    assert.deepEqual(modsIn(copy), modsIn(id));

    await button("Delete").click();
    await button("Delete pack").click();
    await until("the copy to be deleted", () => !existsSync(join(packs, copy)));
    await button("Open pack").click();
  });

  await t.test("export for CurseForge, and import a pack that needs a download", async () => {
    const file = join(shared, "First pack.zip");
    await button("Export").click();
    await page.screenshot({ path: join(screenshots, "export.png") });
    await button("CurseForge pack").click();
    chooseFile(file);
    await page.getByText("First pack was exported").waitFor();
    // Unlike the one from Git, Windows' own tar can read and write zips.
    const tar = join(process.env.SystemRoot, "System32", "tar.exe");
    const folder = mkdtempSync(join(shared, "zip-"));
    execFileSync(tar, ["-xf", file, "-C", folder]);
    const manifest = JSON.parse(readFileSync(join(folder, "manifest.json"), "utf8"));
    assert.equal(manifest.manifestType, "minecraftModpack");
    assert.ok(readdirSync(join(folder, "overrides", "mods")).length > 0);

    // A pack with one mod that nobody has. Its page is never opened here.
    const from = join(folder, "modlist.html");
    const mod = "https://www.curseforge.com/minecraft/mc-mods/modwright-test-mod";
    writeFileSync(from, `${readFileSync(from, "utf8")}<a href="${mod}">Test mod (by me)</a>`);
    const changed = join(shared, "Changed.zip");
    execFileSync(tar, ["-a", "-cf", changed, "-C", folder, "manifest.json", "modlist.html", "overrides"]);
    await button("Your packs").click();
    await button("Import a pack").click();
    chooseFile(changed);
    await page.getByText("1 file is missing").waitFor();
    const copy = readdirSync(packs).find((name) => name !== id);
    assert.deepEqual(modsIn(copy), modsIn(id));
    await page.screenshot({ path: join(screenshots, "missing.png") });

    const jar = join(shared, "test-mod.jar");
    const info = join(folder, "fabric.mod.json");
    writeFileSync(info, JSON.stringify({ schemaVersion: 1, id: "testmod", version: "1.0.0" }));
    execFileSync(tar, ["-a", "-cf", `${jar}.zip`, "-C", folder, "fabric.mod.json"]);
    renameSync(`${jar}.zip`, jar);
    await button("Choose the file for Test mod").click();
    chooseFile(jar);
    await page.getByText("Test mod was added").waitFor();
    assert.ok(modsIn(copy).includes("test-mod.jar"));
    assert.equal(await page.getByText("1 file is missing").count(), 0);

    await button("Delete").click();
    await button("Delete pack").click();
    await button("Import a pack").waitFor();
    await until("the copy to be deleted", () => !existsSync(join(packs, copy)));
    await button("Open pack").click();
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
    const entry = entries()[`modwright-${id}`];
    assert.equal(entry.gameDir.toLowerCase(), join(packs, id, "files").toLowerCase());
    const version = entry.lastVersionId;
    assert.ok(existsSync(join(minecraft, "versions", version, `${version}.json`)));
  });

  await t.test("show Playing, and stop the game", async () => {
    const { gameDir } = entries()[`modwright-${id}`];
    game = spawn("java", ["tests/windows/FakeGame.java", "--gameDir", gameDir]);
    const closed = new Promise((resolve) => game.once("exit", resolve));
    await page.getByText("Playing", { exact: true }).waitFor();
    await sleep(3000); // Its window opens a moment after the program starts.
    await page.screenshot({ path: join(screenshots, "playing.png") });

    // The game still counts as running on every other page.
    await button("Skins").click();
    await page.getByRole("heading", { name: "Your skins" }).waitFor();
    await button("Packs").click();
    await page.getByText("Playing", { exact: true }).waitFor();
    await page.screenshot({ path: join(screenshots, "playing-library.png") });
    await button("Open pack").click();

    // Its files are in use, so nothing may change them now.
    await button("Updates").click();
    await button("Back up now").click();
    await page.getByText("Close Minecraft first", { exact: false }).waitFor();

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
    // Iris can hold Sodium on an older version, and then that has an update too.
    for (const box of await page.getByLabel(/^Update (?!Mod Menu$)/).all()) {
      if ((await box.getAttribute("type")) !== "checkbox") continue;
      t.diagnostic(`${await box.getAttribute("aria-label")}, chosen: ${await box.isChecked()}`);
      await box.uncheck();
    }
    await page.screenshot({ path: join(screenshots, "updates.png") });
    await page.getByRole("button", { name: "Update 1 selected" }).click();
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

  await t.test("make a skin, paint it, undo that, and save it for Minecraft", async () => {
    await button("Your skins").click();
    const old = readdirSync(skins);
    await button("New skin").click();
    await page.getByRole("dialog").getByLabel("Name").fill("Test skin");
    await button("Start painting").click();
    await page.getByRole("heading", { name: "Test skin" }).waitFor();
    const mine = readdirSync(skins).find((name) => !old.includes(name));
    const image = join(skins, mine, "skin.png");
    const before = readFileSync(image);
    const player = await page.locator(".model canvas").boundingBox();
    await page.mouse.click(player.x + player.width / 2, player.y + player.height / 2);
    await until("the paint to be saved", () => !readFileSync(image).equals(before));
    await button("Undo").click();
    await until("the undo to be saved", () => readFileSync(image).equals(before));

    await button("Your skins").click();
    await button("Use in Minecraft").click();
    await button("Save skin file").click();
    const file = join(shared, "Test skin.png");
    chooseFile(file);
    await page.getByText("Saved as Test skin.png").waitFor();
    assert.deepEqual(readFileSync(file), before);
    await button("Done").click();
  });

  await t.test("install over the old version, and keep everything", async () => {
    const mods = modsIn(id);
    await close();
    install();
    await open();
    await page.getByRole("heading", { name: "First pack" }).waitFor();
    assert.deepEqual(modsIn(id), mods);
    await page.screenshot({ path: join(screenshots, "library.png") });
    await button("Skins").click();
    await button("Test skin").waitFor();
    assert.ok(entries()[`modwright-${id}`]);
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
    const saved = readdirSync(packs).map((pack) =>
      JSON.parse(readFileSync(join(packs, pack, "pack.json"), "utf8")),
    );
    assert.ok(saved.some((pack) => pack.origin?.source.kind === "modrinth"));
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

  await t.test("show the real pictures on the pages of mods", async (t) => {
    await button("Modwright").click();
    await button("New pack").click();
    await page.getByLabel("Name").fill("Pictures");
    await page.getByLabel("Minecraft version").selectOption("1.21.1");
    await page.getByLabel("NeoForge").check({ force: true });
    await button("Create pack").click();
    await page.getByRole("searchbox").waitFor();

    // Popular mods with pictures from the most sites that aren't Modrinth's.
    const ask = async (at) => (await fetch(`https://api.modrinth.com/v2/${at}`)).json();
    const facets = '[["project_type:mod"],["versions:1.21.1"],["categories:neoforge"]]';
    const search = new URLSearchParams({ facets, limit: "60", index: "downloads" });
    const ids = (await ask(`search?${search}`)).hits.map((hit) => hit.project_id);
    const popular = await ask(`projects?${new URLSearchParams({ ids: JSON.stringify(ids) })}`);
    const sites = ({ body }) => {
      const found = body.matchAll(/(?:!\[[^\]]*\]\(|<img[^>]*?src=["'])(https?:\/\/[^\s)"']+)/g);
      const hosts = [...found].map(([, url]) => new URL(url).host);
      return new Set(hosts.filter((host) => host !== "cdn.modrinth.com"));
    };
    const outside = popular.filter((mod) => sites(mod).size > 0);
    outside.sort((a, b) => sites(b).size - sites(a).size);
    const titles = new Set(["Sodium", "Create", ...outside.slice(0, 4).map((mod) => mod.title)]);
    t.diagnostic(`Other sites: ${[...new Set(outside.flatMap((mod) => [...sites(mod)]))].join()}`);

    const pictures = () =>
      page.locator(".mod-page").evaluate((it) =>
        [...it.querySelectorAll("img")].map((img) => ({
          from: img.dataset.source ?? img.src,
          shown: img.src,
          ok: img.complete && img.naturalWidth > 0,
        })),
      );
    const wrong = [];
    let fromOutside = 0;
    for (const title of titles) {
      const name = title.replaceAll(/\W+/g, "-");
      await page.getByRole("searchbox").fill(title);
      await button(`About ${title}`).first().click();
      await page.locator(".mod-page .facts", { hasText: "downloads" }).waitFor();
      // Pictures load when they are scrolled to.
      await page.locator(".mod-page").evaluate(async (it) => {
        for (const img of it.querySelectorAll("img")) {
          img.loading = "eager";
          img.scrollIntoView();
          await new Promise((resolve) => setTimeout(resolve, 100));
        }
        window.scrollTo(0, 0);
      });
      const loaded = async () => (await pictures()).every((picture) => picture.ok);
      for (let i = 0; i < 40 && !(await loaded()); i++) await sleep(500);
      await page.screenshot({ path: join(screenshots, `page-${name}.png`) });
      await page.screenshot({ path: join(screenshots, `page-${name}-full.png`), fullPage: true });
      const all = await pictures();
      const other = all.filter((p) => p.ok && new URL(p.from).host !== "cdn.modrinth.com");
      fromOutside += other.length;
      t.diagnostic(`${title}: ${all.length} pictures, ${other.length} from other sites`);
      assert.ok(all[0]?.ok, `the icon of ${title}`);

      const broken = await page
        .locator(".mod-page [data-broken]")
        .evaluateAll((links) => links.map((link) => link.dataset.broken));
      for (const from of [...broken, ...all.filter((p) => !p.ok).map((p) => p.from)]) {
        // Some are gone from the internet, and then nobody can show them.
        const answer = await fetch(from).catch(() => null);
        const exists = answer?.ok && answer.headers.get("content-type")?.startsWith("image/");
        t.diagnostic(`${title} misses ${from}, which ${exists ? "exists" : "is gone"}`);
        if (exists) wrong.push(from);
      }

      const gallery = page.getByRole("button", { name: /^Pictures \(/ });
      if (await gallery.count()) {
        await gallery.click();
        await until(`the gallery of ${title}`, () =>
          page.locator(".gallery img").first().evaluate((img) => img.naturalWidth > 0),
        );
        await page.screenshot({ path: join(screenshots, `gallery-${name}.png`) });
      }
      await page.locator(".mod-page .back").click();
    }
    assert.deepEqual(wrong, []);
    assert.ok(fromOutside > 0, "expected pictures from other sites");
    await button("Delete").click();
    await button("Delete pack").click();
    await button("New pack").waitFor();
  });

  await t.test("uninstall, and keep the packs and skins", async () => {
    await close();
    // This is what puts Modwright in the list of apps in the Windows settings.
    const apps = "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Modwright";
    execFileSync("reg", ["query", apps]);
    execFileSync(join(installed, "uninstall.exe"), ["/S"]);
    await until("the uninstall", () => !existsSync(join(installed, "modwright.exe")));
    assert.ok(existsSync(join(packs, id, "pack.json")));
    assert.equal(readdirSync(skins).length, 2);
  });
});
