import { type FormEvent, useEffect, useState } from "react";
import * as api from "./api";
import { Dialog } from "./ui";

export const loaderChoices: { loader: api.Loader; hint: string }[] = [
  { loader: "fabric", hint: "Light and quick to update" },
  { loader: "neoforge", hint: "Many big content mods" },
  { loader: "forge", hint: "Best for older versions" },
  { loader: "quilt", hint: "Runs most Fabric mods too" },
  { loader: "vanilla", hint: "Just the game, without mods" },
];

export function CreatePack(props: { onClose: () => void; onCreated: (pack: api.Pack) => void }) {
  const [name, setName] = useState("");
  const [versions, setVersions] = useState<string[]>([]);
  const [minecraft, setMinecraft] = useState("");
  const [picked, setPicked] = useState<api.Loader>("fabric");
  const [found, setFound] = useState<{ minecraft: string; loaders: api.Loader[] } | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  useEffect(() => {
    api.minecraftVersions().then(
      (all) => {
        setVersions(all);
        setMinecraft(all[0] ?? "");
      },
      (e) => setError(String(e)),
    );
  }, []);

  useEffect(() => {
    if (!minecraft) return;
    let current = true;
    const show = (loaders: api.Loader[]) => current && setFound({ minecraft, loaders });
    // If this can't be checked, creating the pack still explains what is wrong.
    api.availableLoaders(minecraft).then(show, () => show(loaderChoices.map((c) => c.loader)));
    return () => {
      current = false;
    };
  }, [minecraft]);

  // Nothing while the answer for this Minecraft version is on its way.
  const loaders = found?.minecraft === minecraft ? found.loaders : null;
  const exists = (loader: api.Loader) =>
    loader === "vanilla" || !loaders || loaders.includes(loader);
  // What the player picked comes back when they choose a version that has it.
  const loader = exists(picked) ? picked : (loaderChoices.find((c) => exists(c.loader))?.loader ?? picked);
  const checking = minecraft !== "" && !loaders && loader !== "vanilla";

  async function submit(event: FormEvent) {
    event.preventDefault();
    setBusy(true);
    setError("");
    try {
      props.onCreated(await api.createPack(name, minecraft, loader));
    } catch (e) {
      setError(String(e));
      setBusy(false);
    }
  }

  return (
    <Dialog title="New pack" onClose={props.onClose}>
      <form onSubmit={(e) => void submit(e)}>
        <label>
          Name
          <input value={name} onChange={(e) => setName(e.target.value)} maxLength={80} autoFocus />
        </label>
        <label>
          Minecraft version
          <select value={minecraft} onChange={(e) => setMinecraft(e.target.value)}>
            {versions.map((v) => (
              <option key={v}>{v}</option>
            ))}
          </select>
        </label>
        <fieldset>
          <legend>Mod loader</legend>
          <div className="choices">
            {loaderChoices.map((c) => (
              <label key={c.loader} className="choice">
                <input
                  type="radio"
                  name="loader"
                  checked={loader === c.loader}
                  disabled={!exists(c.loader)}
                  onChange={() => setPicked(c.loader)}
                />
                <strong>{api.loaderNames[c.loader]}</strong>
                <span>{exists(c.loader) ? c.hint : `Not made for ${minecraft}`}</span>
              </label>
            ))}
          </div>
        </fieldset>
        {error && (
          <p className="error" role="alert">
            {error}
          </p>
        )}
        <div className="buttons">
          <button type="button" onClick={props.onClose}>
            Cancel
          </button>
          <button className="primary" disabled={busy || checking || !name.trim() || !minecraft}>
            {busy ? "Creating…" : checking ? "Checking loaders…" : "Create pack"}
          </button>
        </div>
      </form>
    </Dialog>
  );
}
