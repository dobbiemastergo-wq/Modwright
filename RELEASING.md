# Releasing Modwright

Installed copies of Modwright look at the newest release here on GitHub. When its version is higher than theirs, they download it and show an **Update Modwright** button.

## Once: make the signing key

Modwright only installs updates signed with our key. **If the key is lost, installed copies can never update again**, and everyone has to download a new installer by hand. If someone else gets it, they can sign fake updates.

1. Open PowerShell on Windows and paste this line. It makes the key, puts it on your clipboard and opens the right page on GitHub.

   ```powershell
   irm https://raw.githubusercontent.com/dobbiemastergo-wq/Modwright/main/scripts/make-signing-key.ps1 | iex
   ```

2. On that page, name the secret `TAURI_SIGNING_PRIVATE_KEY`, paste the key and click **Add secret**. Then press Enter in PowerShell.
3. The public key is now on your clipboard. It goes in `src-tauri/tauri.conf.json` as `plugins.updater.pubkey`.
4. Back up the `Modwright signing key` folder from your documents somewhere private. Never put the private key in this repository or in a message.

## Each release

1. Raise `version` in `Cargo.toml` and merge that. An update needs a higher version than the one people have.
2. Under **Actions**, open **Release**, choose **Run workflow** and write what's new. Players see that text.
3. Try the installer in the [draft release](https://github.com/dobbiemastergo-wq/Modwright/releases), then publish the draft. Publishing sends the update to everyone.
