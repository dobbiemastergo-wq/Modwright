# Packyard

An open-source launcher for Minecraft: Java Edition on Windows that makes modpacks easy to build and safe to update.

> **Status:** early development. You can make packs, add mods, resource packs and shaders from Modrinth, install Modrinth modpacks, bring packs over from the Modrinth App, update packs safely, import and export pack files, make a server for a pack, share a pack's mods with a code, play through the official Minecraft Launcher, look after each pack's worlds, screenshots and logs, and make and save skins. There is no release to download yet.

## Planned features

- **Modpack making:** pick a Minecraft version and mod loader, search for mods, and add them with a click. Required mods are added automatically.
- **Library:** search, sort and group your packs, copy one, and see which have updates.
- **Your own files:** drag mods, resource packs and shaders from a folder onto a pack. Files that you put in a pack's folder yourself show up too.
- **Safe updates:** before a pack changes, Packyard checks the mods' own compatibility rules and explains what would break. If the newest version of a mod would, you get the newest one that works. Every update can be undone.
- **Try a mod:** add a mod on trial. After you play, keep it, or undo it together with what it brought along.
- **Safe removing:** before a mod goes, see which worlds you played with it and back up just those. Mods that only it needed can go too.
- **Make it faster:** one button suggests well-known performance mods that fit the pack, and leaves out what clashes with it.
- **Find the broken mod:** when a pack crashes or acts strange, Packyard switches part of the mods off, you play and say whether it still happens, until only the cause is left. Your worlds are put away in the meantime, and everything is put back afterwards.
- **Another version:** change a pack's Minecraft version or mod loader. Packyard first shows which mods have a version for it, then makes a changed copy, or changes the pack after a backup.
- **Mod pages:** read a mod's description, pictures and changelogs, choose which version to install, and keep a mod on the version it has.
- **Import and export:** Modrinth packs (`.mrpack`) both ways, CurseForge packs (`.zip`) as far as that goes without access to CurseForge's API, and packs from Prism Launcher, MultiMC or a zip with mods. Mods that are only on CurseForge are downloaded by you, and Packyard adds them.
- **Downloads:** every install and update is in one list, with its progress and a cancel button, while you keep using the app. Cancelling one leaves the pack as it was.
- **Settings:** RAM, window size and Java options for all packs or for one, with a suggestion that suits the pack and the PC. A pack can have its own name and Java, and one of 38 drawn landscapes or your own picture as its cover. New packs start with your own Minecraft options and keybinds, and you can copy those from one pack to others.
- **Servers:** go straight back to a server you played on, with the pack you used.
- **Your own server:** makes a zip that runs a Minecraft server for a pack, without the mods that only players need. It downloads the server from Mojang after you agree with Minecraft's EULA.
- **On your desktop:** a pack can have a shortcut that plays it, and double-clicking an `.mrpack` file shows what is in it before you import it.
- **Share codes:** a code holds the mod list itself, so sharing needs no server or account. Settings and mods that aren't on Modrinth are left out.
- **Whole modpacks:** update a pack to a newer version from Modrinth or a friend while your worlds, settings and own mods stay. Compare your mods with a friend's and match them in one go.
- **Storage:** see how much space each pack and backup takes, and delete old backups and loader versions that no pack uses.
- **Skins:** a skin library with a 3D preview and a built-in editor. Import a file or copy the skin a player wears. You add the skin in the official launcher, until Packyard has its own sign-in.

Packyard is only a launcher. In-game features such as a HUD come from the mods you install.

## Development

Packyard is built with [Tauri 2](https://v2.tauri.app/). `crates/core` holds everything that isn't interface, `src-tauri` is the desktop app around it, and `src` is the React interface. It supports Fabric, NeoForge, Forge and Quilt, and packs without a mod loader; what is specific to Forge and Quilt is in `crates/core/src/loaders`.

With [Tauri's prerequisites](https://v2.tauri.app/start/prerequisites/) and Node.js 22 installed:

```sh
npm ci
npm run tauri dev      # run the app
npm test               # run the interface tests
cargo test             # run the other tests
npm run tauri build    # make a Windows installer
```

Every pull request gets the fast checks. Before one is merged, give it the `full tests` label, so that the app is also installed, used and updated on Windows.

Installed copies update themselves from this repository's releases. [RELEASING.md](RELEASING.md) explains how to make one.

## Accounts and game files

Packyard has no sign-in of its own. It adds each pack to the official Minecraft Launcher as an installation with its own game folder, and you sign in and press Play there. Game files are never included in this repository.

Packs are kept in the `Packyard` folder in your user folder. Packs from when the app was called Modwright move there when you open Packyard.

## Licence

[GNU General Public License, version 3](LICENSE).

Packyard is not an official Minecraft product. It is not approved by or associated with Mojang or Microsoft.

The interface uses the [Rubik](https://github.com/googlefonts/rubik) typeface, under the SIL Open Font License 1.1.
