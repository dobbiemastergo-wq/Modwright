# Modwright

An open-source launcher for Minecraft: Java Edition on Windows that makes modpacks easy to build and safe to update.

> **Status:** planning. There is nothing to download yet. The features below are what we intend to build.

## Planned features

- **Modpack making:** pick a Minecraft version and mod loader, search for mods, and add them with a click. Required mods are added automatically.
- **Safe updates:** updates are tried on a copy of the pack first. Modwright checks the mods' own compatibility rules, test launches the copy, and explains what broke if it fails. Every update can be undone.
- **Import and export:** Modrinth packs (`.mrpack`), with CurseForge support planned if API access is approved.
- **Skins:** a skin library with a 3D preview, one-click changing, and a built-in editor.

Modwright is only a launcher. In-game features such as a HUD come from the mods you install.

## Planned technology

A Rust core with a React and TypeScript interface, built on [Tauri 2](https://v2.tauri.app/). Fabric and NeoForge come first, then Forge and Quilt.

## Accounts and game files

Players will sign in with their own Microsoft account, on Microsoft's own page. Game files will be downloaded from Mojang's servers and are never included in this repository.

## Licence

[GNU General Public License, version 3](LICENSE).

Modwright is not an official Minecraft product. It is not approved by or associated with Mojang or Microsoft.
