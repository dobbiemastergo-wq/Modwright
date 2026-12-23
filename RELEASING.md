# Releasing Modwright

Installed copies of Modwright look at the newest release here on GitHub. When its version is higher than theirs, they download it and show an **Update Modwright** button.

## Once: make the signing key

Modwright only installs updates signed with our key. **If the key is lost, installed copies can never update again**, and everyone has to download a new installer by hand. If someone else gets it, they can sign fake updates.

1. Open PowerShell on Windows and run:

   ```powershell
   cd $HOME
   curl.exe -L -o tauri.zip https://github.com/tauri-apps/tauri/releases/download/tauri-cli-v2.13.1/cargo-tauri-x86_64-pc-windows-msvc.zip
   Expand-Archive tauri.zip tauri-tool
   .\tauri-tool\cargo-tauri.exe signer generate --ci -w modwright-update.key
   Get-Content modwright-update.key -Raw | Set-Clipboard
   ```

   The private key is now on your clipboard.
2. Add a [new repository secret](https://github.com/dobbiemastergo-wq/Modwright/settings/secrets/actions/new) named `TAURI_SIGNING_PRIVATE_KEY`, and paste the key as its value.
3. Back up `modwright-update.key` from your user folder somewhere private, such as a password manager. Never put it in this repository or in a message.
4. Put the contents of `modwright-update.key.pub` in `src-tauri/tauri.conf.json` as `plugins.updater.pubkey`. This one is public.

## Each release

1. Raise `version` in `Cargo.toml` and merge that. An update needs a higher version than the one people have.
2. Under **Actions**, open **Release**, choose **Run workflow** and write what's new. Players see that text.
3. Try the installer in the [draft release](https://github.com/dobbiemastergo-wq/Modwright/releases), then publish the draft. Publishing sends the update to everyone.
