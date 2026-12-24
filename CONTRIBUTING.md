# Helping with Packyard

**Found a problem?** [Open an issue](https://github.com/dobbiemastergo-wq/Packyard/issues/new/choose). If the game crashed, add the log: open the pack, go to **Worlds and logs**, open the log and press **Copy to share**. Packyard takes your Windows name, sign-in tokens and server addresses out, but chat messages and your player name are still in it, and everyone can read an issue.

**Have an idea?** Open an issue for that too, before you build something large.

**Changing the code?** The [README](README.md#development) explains how to run the app and its tests. Before you open a pull request, run:

```sh
npm run build
npm test
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Texts in the app are short and plain, and say what happens instead of how it works.

What you add is shared under the project's licence, the [GPL 3.0](LICENSE). Don't add game files, or mods and pictures that you may not share.
