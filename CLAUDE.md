# Packyard

Before changing code, read "Changing the code?" in [CONTRIBUTING.md](CONTRIBUTING.md): the rules for colours, sizes and texts, and the checks. Skip the rest unless the task needs it.

The README, the website in `docs` and their pictures are updated once per release, not per change: [RELEASING.md](RELEASING.md). In a cloud session, run `npm run pictures` with `BROWSER_PATH=/opt/pw-browsers/chromium`.

## Where things are

A feature usually has the same name in all three layers. Start there instead of searching everywhere.

- `src/`: the React interface. A folder per feature, or a `.tsx` file at the top for the main pages. Calls to Rust are in `api.ts` or `*Api.ts` files. Shared parts: `ui.tsx`, `icons.tsx`, `styles.css`.
- `src-tauri/src/`: the commands the interface calls, a file per feature, listed in `main.rs`.
- `crates/core/src/`: everything else. `store/<feature>.rs` works on packs, with tests in `store/tests/`. `api.rs` talks to Modrinth, `loaders/` is Forge and Quilt, `handoff.rs` plays through the Minecraft Launcher.

Names that don't say it: `history/` is worlds, screenshots and logs of a pack; `whole/` updates a whole modpack and compares with a friend's; `trying/` is trying mods and removing files; `culprit` is Find the broken mod; `crash` (`crashed.rs`) explains a crash; `modPage/` is also the modpack and maker pages.

## Checks while working

Run what covers the change, and the full list in CONTRIBUTING.md once, before the pull request.

- Interface: `npm ci` once, then `npx tsc --noEmit` and `npx vitest run --dir src <folder or name>`.
- Core: `cargo test -p modwright-core <name>`.
- Merging: only risky changes (worlds, backups, updates, installing) need the `full tests` label first.
- `src-tauri` needs Tauri's system libraries to compile. Without them, the pull request's Windows build checks it.
