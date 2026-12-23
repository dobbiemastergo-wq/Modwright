// Installs an old Modwright and updates it to a new one the way a player would.
// .github/workflows/app-update.yml builds both, and this serves the new one.
//
// It installs Modwright, so it only runs on a build machine.

import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import { mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { homedir } from "node:os";
import { join } from "node:path";
import { after, before, test } from "node:test";
import { setTimeout as sleep } from "node:timers/promises";
import { chromium } from "playwright-core";

assert.ok(process.env.CI, "This test changes the PC it runs on. Run it on a build machine.");

const PORT = 9333;
const POLICY = "HKLM\\Software\\Policies\\Microsoft\\Edge\\WebView2\\AdditionalBrowserArguments";
const NEW = process.env.NEW;
const exe = join(process.env.LOCALAPPDATA, "Modwright", "modwright.exe");
const keepsake = join(homedir(), "Modwright", "packs", "keepsake.txt");
const served = "target/release/bundle/nsis";
const screenshots = "test-screenshots";

let app, browser, page;
let tamper = true;
let downloads = 0;

const server = createServer((request, response) => {
  const file = readFileSync(join(served, request.url));
  if (request.url.endsWith(".exe")) {
    if (tamper) file[file.length - 1] ^= 1;
    response.on("finish", () => downloads++);
  }
  response.end(file);
});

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
const installedVersion = () => powershell(`(Get-Item '${exe}').VersionInfo.ProductVersion`);
const running = () =>
  powershell("@(Get-Process modwright -ErrorAction SilentlyContinue).Id -join ','");
const updateButton = () => page.getByRole("button", { name: "Update Modwright", exact: true });

async function open() {
  app = spawn(exe, { stdio: "ignore" });
  await connect();
}

async function connect() {
  browser = await until("the app to open", () =>
    chromium.connectOverCDP(`http://127.0.0.1:${PORT}`).catch(() => null),
  );
  page = await until("the window", () => browser.contexts()[0]?.pages()[0]);
  page.setDefaultTimeout(60_000);
}

before(async () => {
  mkdirSync(screenshots, { recursive: true });
  mkdirSync(join(keepsake, ".."), { recursive: true });
  writeFileSync(keepsake, "still here");
  await new Promise((resolve) => server.listen(9444, "127.0.0.1", resolve));
  const setup = readdirSync("old").find((name) => name.endsWith("-setup.exe"));
  execFileSync(join("old", setup), ["/S"]);
  assert.notEqual(installedVersion(), NEW);
  // Lets the test control the window. Build machines run everything as an
  // administrator, and then WebView2 ignores the environment variable for this.
  execFileSync("reg", [
    ...["add", POLICY, "/v", "modwright.exe", "/f"],
    ...["/d", `--remote-debugging-port=${PORT}`],
  ]);
});

after(async () => {
  await page?.screenshot({ path: join(screenshots, "update-end.png") }).catch(() => {});
  await browser?.close().catch(() => {});
  powershell("Get-Process modwright -ErrorAction SilentlyContinue | Stop-Process -Force");
  execFileSync("reg", ["delete", POLICY, "/v", "modwright.exe", "/f"]);
  server.closeAllConnections();
  server.close();
});

test("Modwright updates itself", async (t) => {
  await t.test("refuse an installer that was changed after signing", async () => {
    await open();
    await until("the download", () => downloads === 1);
    await sleep(3000);
    assert.equal(await updateButton().count(), 0);
    await browser.close();
    app.kill();
    await until("the app to close", () => !running());
    tamper = false;
  });

  await t.test("offer the new version", async () => {
    await open();
    await updateButton().click();
    await page.getByText(`Modwright ${NEW} is ready`).waitFor();
    await page.getByText("Made for the update test.").waitFor();
    await page.screenshot({ path: join(screenshots, "update-ready.png") });
  });

  await t.test("install it, open again and keep the packs", async () => {
    const old = String(app.pid);
    await page.getByRole("button", { name: "Restart and update", exact: true }).click();
    await until("the new version", () => installedVersion() === NEW, 90);
    const id = await until("the app to open again", () => {
      const now = running();
      return now && now !== old && now;
    });
    await browser.close();
    await connect();
    await page.getByRole("button", { name: "New pack", exact: true }).waitFor();
    await sleep(3000);
    assert.equal(running(), id, "the new version stays open");
    assert.equal(await updateButton().count(), 0, "there is nothing newer");
    assert.equal(readFileSync(keepsake, "utf8"), "still here");
  });
});
