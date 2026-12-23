import * as api from "./api";
import { Memory, Setting, TextSetting, WindowSize } from "./controls";
import { PackFilesSetting } from "./desktop";
import "./settings.css";
import { useSaved } from "./useSaved";

/** Where the slider starts when the player takes over. */
const usualMemory = 4;

/** What every pack uses, unless it has its own setting. */
export function SettingsPage({ onError }: { onError: (error: unknown) => void }) {
  const [page, setPage] = useSaved(
    api.appSettings,
    (next) => api.saveAppSettings(next.defaults),
    onError,
  );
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
        <PackFilesSetting onError={onError} />
      </div>
    </>
  );
}
