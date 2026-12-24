import * as api from "./api";
import { Check, Memory, Setting, TextSetting, WindowSize } from "./controls";
import { NewPacks } from "./GameSettings";
import { useSaved } from "./useSaved";

/** Where the slider starts when the player takes over. */
const usualMemory = 4;

/** What every pack uses, unless it has its own setting. */
export function MinecraftSettings(props: { onError: (error: unknown) => void }) {
  const [page, setPage] = useSaved(
    api.appSettings,
    (next) => api.saveAppSettings(next.defaults),
    props.onError,
  );
  if (!page) return null;

  const { defaults, memory, cards } = page;
  const set = (change: Partial<api.Defaults>) =>
    setPage({ ...page, defaults: { ...defaults, ...change } });

  return (
    <>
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
      {cards.length > 1 && (
        <Setting
          title="Graphics card"
          text={`This PC has more than one: ${cards.join(" and ")}. Windows often picks the slow one for Minecraft.`}
        >
          <Check
            label="Use the fast one"
            checked={!defaults.windows_chooses_card}
            onChange={(fast) => set({ windows_chooses_card: !fast })}
          />
        </Setting>
      )}
      <Setting title="Extra Java options" text="Only if a mod or a guide asks for them.">
        <TextSetting
          label="Extra Java options"
          value={defaults.java_args}
          placeholder="None"
          onChange={(java_args) => set({ java_args })}
        />
      </Setting>
      <NewPacks onError={props.onError} />
    </>
  );
}
