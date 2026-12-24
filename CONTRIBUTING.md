# Helping with Packyard

**Did Minecraft crash?** Packyard helps you with that itself, so it doesn't need an issue. Open the pack to see what most likely went wrong and how to fix it. If the crash doesn't say, press **Find the broken mod** there.

**Is something wrong in Packyard itself?** [Open an issue](https://github.com/dobbiemastergo-wq/Packyard/issues/new/choose). For example, a button does nothing, or Packyard names the wrong mod.

**Have an idea?** Open an issue for that too, before you build something large.

**Changing the code?** The [README](README.md#development) explains how to run the app and its tests. Before you open a pull request, run:

```sh
npm run build
npm test
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Colours come from [src/styles.css](src/styles.css), never from a page itself, so that everything follows the light theme and the colour someone picked. Fill with `--accent`, and use `--mark` for lines, icons and text in that colour.

Sizes come from there too, so that every page looks like the same app:

- Text is `--small`, `--body`, `--strong`, `--title` or `--large`.
- Corners are `--round-s` for marks, `--round` for controls, `--round-m` for rows and cards, and `--round-l` for panels and dialogs.
- Panels, cards and rows have a thin `--edge` around them. Fields and choices have a `--line`.
- One button on a page is `primary`: what someone most likely came to do. Others are plain, or `quiet` when they are rarely needed.
- Parts of a page are `page-tabs`. A choice between two or three things sits in one box, as in Settings.

Texts in the app are short and plain, and say what happens instead of how it works.

## Keep the website and README current

When a feature is added or something looks different, change these in the same pull request:

- [README.md](README.md) and the website, [docs/index.html](docs/index.html). Only describe what is in the app.
- The pictures they share. `npm run pictures` makes them all again from the app's interface with example packs, and `npm run pictures updates` makes one. It uses Microsoft Edge. To use another Chromium browser, put its path in `BROWSER_PATH`. [The script](scripts/pictures/pictures.mjs) also says how to add a picture.

To see the website, run `npx vite docs`.

What you add is shared under the project's licence, the [GPL 3.0](LICENSE). Don't add game files, or mods and pictures that you may not share.
