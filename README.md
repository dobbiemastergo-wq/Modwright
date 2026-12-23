# Modwright

An open-source launcher for Minecraft: Java Edition on Windows that makes modpacks easy to build and safe to update.

> **Status:** early development. You can make packs, add mods from Modrinth, and import and export `.mrpack` files. You can't start the game from Modwright yet, and there is no release to download.

## Planned features

- **Modpack making:** pick a Minecraft version and mod loader, search for mods, and add them with a click. Required mods are added automatically.
- **Safe updates:** updates are tried on a copy of the pack first. Modwright checks the mods' own compatibility rules, test launches the copy, and explains what broke if it fails. Every update can be undone.
- **Import and export:** Modrinth packs (`.mrpack`), with CurseForge support planned if API access is approved.
- **Skins:** a skin library with a 3D preview, one-click changing, and a built-in editor.

Modwright is only a launcher. In-game features such as a HUD come from the mods you install.

## Development

Modwright is built with [Tauri 2](https://v2.tauri.app/). `crates/core` holds everything that isn't interface, `src-tauri` is the desktop app around it, and `src` is the React interface. Fabric and NeoForge come first, then Forge and Quilt.

With [Tauri's prerequisites](https://v2.tauri.app/start/prerequisites/) and Node.js 22 installed:

```sh
npm ci
npm run tauri dev      # run the app
cargo test             # run the tests
npm run tauri build    # make a Windows installer
```

## Accounts and game files

Players will sign in with their own Microsoft account, on Microsoft's own page. Game files will be downloaded from Mojang's servers and are never included in this repository.

## Licence

[GNU General Public License, version 3](LICENSE).

Modwright is not an official Minecraft product. It is not approved by or associated with Mojang or Microsoft.
