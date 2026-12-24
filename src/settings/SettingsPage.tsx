import { explainCrashes, explainsCrashes } from "../crash/api";
import * as api from "./api";
import { Check, Memory, Setting, TextSetting, WindowSize } from "./controls";
import { NewPacks } from "./GameSettings";
import { PackFilesSetting } from "./desktop";
import { LookSettings } from "./LookSettings";
import "./settings.css";
import { useSaved } from "./useSaved";

/** Where the slider starts when the player takes over. */
const usualMemory = 4;

/** What every pack uses, unless it has its own setting. */
export function SettingsPage(props: {
  onStorage: () => void;
  onError: (error: unknown) => void;
}) {
  const [page, setPage] = useSaved(
    api.appSettings,
    (next) => api.saveAppSettings(next.defaults),
    props.onError,
  );
  const [explains, setExplains] = useSaved(explainsCrashes, explainCrashes, props.onError);
  if (!page) return null;

  const { defaults, memory } = page;
  const set = (change: Partial<api.Defaults>) =>
    setPage({ ...page, defaults: { ...defaults, ...change } });

  return (
    <>
      <div className="settings-heading">
        <h1>Settings for all packs</h1>
        <p>You can change these for one pack in that pack's own settings.</p>
      </div>
      <div className="settings">
        <Setting title="RAM" text="How much memory Minecraft may use.">
          <Memory
            value={defaults.memory}
            advice={memory}
            suggested={Math.min(usualMemory, memory.most)}
            automaticText="Packyard picks what suits each pack and this PC."
            onChange={(memory) => set({ memory })}
          />
        </Setting>
        <Setting title="Window size" text="How large Minecraft's window opens.">
          <WindowSize value={defaults.window} onChange={(window) => set({ window })} />
        </Setting>
        <Setting title="Extra Java options" text="Only if a mod or a guide asks for them.">
          <TextSetting
            label="Extra Java options"
            value={defaults.java_args}
            placeholder="None"
            onChange={(java_args) => set({ java_args })}
          />
        </Setting>
        <NewPacks onError={props.onError} />
        <LookSettings />
        <Setting title="Crashes" text="After a crash, see what went wrong and how to fix it.">
          {explains !== null && (
            <Check label="Explain crashes" checked={explains} onChange={setExplains} />
          )}
        </Setting>
        <Setting title="Storage" text="See what takes up space, and delete old backups.">
          <div className="buttons">
            <button onClick={props.onStorage}>Open storage</button>
          </div>
        </Setting>
        <PackFilesSetting onError={props.onError} />
      </div>
    </>
  );
}
