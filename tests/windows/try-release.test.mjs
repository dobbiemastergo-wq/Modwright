// Updates the real, published old version. With LIVE it presses the app's own
// button, and otherwise it runs the draft's installer the way the updater does.
import assert from "node:assert/strict";
import { execFileSync, spawn, spawnSync } from "node:child_process";
import { mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import { join } from "node:path";
import { after, test } from "node:test";
import { setTimeout as sleep } from "node:timers/promises";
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

test(`${OLD} becomes ${NEW}${LIVE ? " with its own button" : ""}`, async () => {
  const policy = ["add", POLICY, "/v", "packyard.exe", "/f", "/d", `--remote-debugging-port=${PORT}`];
  execFileSync("reg", policy);
  execFileSync(setup("old"), ["/S"]);
  assert.equal(version(), OLD);
  spawn(exe, { stdio: "ignore" });
  await connect();

  await button("New pack").click();
  await page.getByLabel("Name").fill("Old pack");
  await page.getByLabel("Minecraft version").selectOption("1.21.1");
  await button("Create pack").click();
  await page.getByRole("searchbox").fill("Mod Menu");
  await button("Add Mod Menu").click();
  await page.getByText("Added Mod Menu", { exact: false }).waitFor();
  const [id] = readdirSync(packs).filter((name) => !name.startsWith("."));
  const files = join(packs, id, "files");
  const world = join(files, "saves", "World", "level.dat");
  mkdirSync(join(world, ".."), { recursive: true });
  writeFileSync(world, "still here");
  const mods = readdirSync(join(files, "mods")).sort();
  assert.ok(mods.length > 1);
  await page.evaluate(() => localStorage.setItem("try-release", "remembered"));
  await sleep(2000);
  const before = running();

  if (LIVE) {
    const update = page.getByRole("button", { name: "Update Packyard", exact: true });
    await update.click();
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
  const seen = () => page.locator("body").innerText();
  console.log("PACKS PAGE:\n" + (await seen()));
  await page.getByRole("button", { name: /^Old pack/ }).first().click();
  await sleep(3000);
  console.log("PACK PAGE:\n" + (await seen()));
  await page.getByText("Mod Menu").first().waitFor();
  assert.equal(await page.evaluate(() => localStorage.getItem("try-release")), "remembered");
  assert.equal(readFileSync(world, "utf8"), "still here");
  assert.deepEqual(readdirSync(join(files, "mods")).sort(), mods);
  assert.equal(await page.getByText("couldn't be read", { exact: false }).count(), 0);
  await sleep(3000);
  assert.ok(running(), "it stays open");
  assert.equal(version(), NEW);
});
