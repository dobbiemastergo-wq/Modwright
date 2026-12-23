// Writes latest.json, the file installed copies of Modwright read to find a new
// version. It goes next to the installer that `tauri build` made.
//
//   node scripts/latest-json.mjs <version> <public key> <download folder URL>
//
// What's new is read from the NOTES environment variable.

import assert from "node:assert/strict";
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const [version, publicKey, url] = process.argv.slice(2);
const folder = "target/release/bundle/nsis";
const installer = `Modwright_${version}_x64-setup.exe`;
const signature = readFileSync(join(folder, `${installer}.sig`), "utf8").trim();

/** Keys and signatures name the key pair they belong to, in the same place. */
function keyId(encoded) {
  const line = Buffer.from(encoded, "base64").toString().split("\n")[1];
  return Buffer.from(line, "base64").subarray(2, 10).toString("hex");
}
assert.equal(
  keyId(signature),
  keyId(publicKey),
  "The signing key doesn't belong to the public key in tauri.conf.json. Nobody could update to or from this version.",
);

const latest = {
  version,
  notes: process.env.NOTES ?? "",
  platforms: { "windows-x86_64": { signature, url: `${url}/${installer}` } },
};
writeFileSync(join(folder, "latest.json"), JSON.stringify(latest, null, 2));
