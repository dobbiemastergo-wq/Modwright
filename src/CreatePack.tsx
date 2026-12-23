import { type FormEvent, useEffect, useState } from "react";
import * as api from "./api";
import { Dialog } from "./ui";

export const loaderChoices: { loader: api.Loader; hint: string }[] = [
  { loader: "fabric", hint: "Light and quick to update" },
  { loader: "neoforge", hint: "Many big content mods" },
  { loader: "forge", hint: "Best for older versions" },
  { loader: "quilt", hint: "Runs most Fabric mods too" },
];

export function CreatePack(props: { onClose: () => void; onCreated: (pack: api.Pack) => void }) {
  const [name, setName] = useState("");
  const [versions, setVersions] = useState<string[]>([]);
  const [minecraft, setMinecraft] = useState("");
  const [loader, setLoader] = useState<api.Loader>("fabric");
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
                  onChange={() => setLoader(c.loader)}
                />
                <strong>{api.loaderNames[c.loader]}</strong>
                <span>{c.hint}</span>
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
          <button className="primary" disabled={busy || !name.trim() || !minecraft}>
            {busy ? "Creating…" : "Create pack"}
          </button>
        </div>
      </form>
    </Dialog>
  );
}
