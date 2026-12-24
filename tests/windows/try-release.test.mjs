// Updates the real, published old version. With LIVE it presses the app's own
// button, and otherwise it runs the draft's installer the way the updater does.
import assert from "node:assert/strict";
import { execFileSync, spawn, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdirSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";
import { after, test } from "node:test";
import { setTimeout as sleep } from "node:timers/promises";
import { gzipSync } from "node:zlib";
import { chromium } from "playwright-core";

assert.ok(process.env.CI, "This test changes the PC it runs on.");
const PORT = 9333;
const POLICY = "HKLM\\Software\\Policies\\Microsoft\\Edge\\WebView2\\AdditionalBrowserArguments";
const { OLD, NEW, LIVE, LOCALAPPDATA } = process.env;
const exe = join(LOCALAPPDATA, "Packyard", "packyard.exe");
const packs = join(homedir(), "Packyard", "packs");
let browser, page;

async function until(what, check, seconds = 60) {
  for (let i = 0; i < seconds * 2; i++) {
    const value = await check();
    if (value) return value;
    await sleep(500);
  }
  assert.fail(`Waited ${seconds} seconds for ${what}`);
}
const powershell = (command) =>
  execFileSync("powershell", ["-NoProfile", "-Command", command], { encoding: "utf8" }).trim();
const version = () => powershell(`(Get-Item '${exe}').VersionInfo.ProductVersion`);
const running = () => powershell("@(Get-Process packyard -ErrorAction SilentlyContinue).Id -join ','");
const button = (name) => page.getByRole("button", { name, exact: true });
const setup = (folder) => join(folder, readdirSync(folder).find((n) => n.endsWith("-setup.exe")));
async function connect() {
  browser = await until("the app", () =>
    chromium.connectOverCDP(`http://127.0.0.1:${PORT}`).catch(() => null),
  );
  page = await until("the window", () => browser.contexts()[0]?.pages()[0]);
  page.setDefaultTimeout(60_000);
}

after(async () => {
  await browser?.close().catch(() => {});
  spawnSync("taskkill", ["/F", "/IM", "packyard.exe"]);
});

/** Calls the app the way its window does. A null `progress` becomes a listener. */
const call = (command, input = {}) =>
  page.evaluate(
    ([command, input]) => {
      const tauri = window.__TAURI_INTERNALS__;
      if ("progress" in input) {
        input.progress = `__CHANNEL__:${tauri.transformCallback(() => {})}`;
      }
      return tauri.invoke(command, input);
    },
    [command, input],
  );

/** What the game writes down about a world, with only what this test looks at. */
function levelFile(name) {
  const text = (value) => {
    const size = Buffer.alloc(2);
    size.writeUInt16BE(value.length);
    return Buffer.concat([size, Buffer.from(value)]);
  };
  const long = (value) => {
    const data = Buffer.alloc(8);
    data.writeBigInt64BE(BigInt(value));
    return data;
  };
  const tag = (kind, key, data) => Buffer.concat([Buffer.from([kind]), text(key), data]);
  const group = (key, ...tags) => tag(10, key, Buffer.concat([...tags, Buffer.from([0])]));
  const data = group(
    "Data",
    tag(8, "LevelName", text(name)),
    tag(4, "LastPlayed", long(Date.now())),
    group("WorldGenSettings", tag(4, "seed", long(42))),
  );
  return gzipSync(group("", data));
}

/** Every file in a folder, with what is in it. */
function contents(folder) {
  const all = {};
  for (const entry of readdirSync(folder, { recursive: true, withFileTypes: true })) {
    if (!entry.isFile()) continue;
    const path = join(entry.parentPath, entry.name);
    all[path.slice(folder.length)] = createHash("sha256").update(readFileSync(path)).digest("hex");
  }
  return all;
}

test(`${OLD} becomes ${NEW}${LIVE ? " with its own button" : ""}`, async () => {
  const policy = ["add", POLICY, "/v", "packyard.exe", "/f", "/d", `--remote-debugging-port=${PORT}`];
  execFileSync("reg", policy);
  execFileSync(setup("old"), ["/S"]);
  assert.equal(version(), OLD);
  spawn(exe, { stdio: "ignore" });
  await connect();
  await button("New pack").waitFor();

  const make = { name: "Old pack", minecraft: "1.21.1", loader: "fabric" };
  const { id } = await call("create_pack", make);
  const add = (kind, project) =>
    call("add_content", { id, kind, project, version: null, withShaderMod: false, progress: null });
  await add("mod", "modmenu");
  await add("resourcepack", "faithful-32x");
  const pack = join(packs, id);
  const files = join(pack, "files");
  const world = join(files, "saves", "World");
  mkdirSync(world, { recursive: true });
  writeFileSync(join(world, "level.dat"), levelFile("My world"));
  writeFileSync(join(world, "notes.txt"), "still here");
  mkdirSync(join(files, "config"), { recursive: true });
  writeFileSync(join(files, "config", "mine.json"), '{"mine": true}');
  await call("back_up_world", { id, world: "World" });
  const kept = await call("back_up", { id, progress: null });
  await call("back_up", { id, progress: null });
  const { defaults } = await call("app_settings");
  await call("save_app_settings", { defaults: { ...defaults, memory: 5 } });
  await page.evaluate(() => localStorage.setItem("try-release", "remembered"));
  await sleep(2000);
  const old = contents(pack);
  const oldList = await call("list_packs");
  console.log(Object.keys(old).join("\n"));
  assert.ok(Object.keys(old).filter((name) => name.includes("modmenu")).length >= 3);
  const before = running();

  if (LIVE) {
    await page.getByRole("button", { name: "Update Packyard", exact: true }).click();
    await page.getByText(`Packyard ${NEW} is ready`).waitFor();
    console.log(await page.locator(".release-notes").textContent());
    await button("Restart and update").click();
  } else {
    await browser.close();
    execFileSync("taskkill", ["/F", "/IM", "packyard.exe"]);
    spawn(setup("new"), ["/P", "/R", "/UPDATE"], { stdio: "ignore" });
  }
  await until("the new version", () => version() === NEW, 120);
  await until("the app to open again", () => running() && running() !== before);
  await browser.close();
  await connect();
  await button("New pack").waitFor();
  // After it opens, the old backups start to share their mods.
  const backedUp = Object.keys(old).find((n) => /backups.*modmenu/.test(n) && n.includes(kept.id));
  await until("the backups to share", () => statSync(join(pack, backedUp)).nlink === 2);
  await sleep(3000);

  const same = (inside = "") => {
    const now = contents(pack);
    for (const [name, hash] of Object.entries(old)) {
      if (name.startsWith(inside)) assert.equal(now[name], hash, name);
    }
  };
  same();
  const list = await call("list_packs");
  assert.deepEqual(list.unreadable, []);
  assert.deepEqual(
    list.packs.map((p) => [p.id, p.name, p.files.map((f) => f.path)]),
    oldList.packs.map((p) => [p.id, p.name, p.files.map((f) => f.path)]),
  );
  assert.equal((await call("app_settings")).defaults.memory, 5);
  assert.equal(await page.evaluate(() => localStorage.getItem("try-release")), "remembered");
  const worlds = await call("list_worlds", { id });
  console.log(JSON.stringify(worlds));
  assert.equal(worlds.length, 1);
  const backups = await call("list_backups", { id });
  assert.equal(backups.length, 2);

  await page.getByText("Open pack").first().click();
  await page.getByText("Mod Menu").first().waitFor();
  console.log(await page.locator("body").innerText());

  // A backup from the old version still brings everything back.
  const [mod] = readdirSync(join(files, "mods")).filter((name) => name.startsWith("modmenu"));
  rmSync(join(files, "mods", mod));
  rmSync(join(files, "config", "mine.json"));
  writeFileSync(join(world, "notes.txt"), "changed");
  await call("restore_backup", { id, backup: kept.id, worlds: true, progress: null });
  same("\\files\\");
  // The pack has its own copy again, not the file of the backup.
  assert.equal(statSync(join(files, "mods", mod)).nlink, 1);
  await call("restore_world", { id, world: "World", backup: worlds[0].backups[0].id });
  assert.equal(readFileSync(join(world, "notes.txt"), "utf8"), "still here");
  assert.ok(running(), "it stays open");
  assert.equal(version(), NEW);
});
