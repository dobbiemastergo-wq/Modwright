import { GeneralSettings } from "./GeneralSettings";
import { LookSettings } from "./LookSettings";
import { MinecraftSettings } from "./MinecraftSettings";
import "./settings.css";

/** A new kind of setting gets a tab here, and its own component below. */
const tabs = {
  minecraft: {
    name: "Minecraft",
    text: "For all your packs. A pack can have its own RAM, window size and Java options in its Pack settings.",
  },
  look: { name: "Look", text: "How Packyard looks." },
  general: { name: "General", text: "What Packyard does, and what it keeps on your PC." },
};
export type SettingsTab = keyof typeof tabs;

export function SettingsPage(props: {
  tab: SettingsTab;
  onTab: (tab: SettingsTab) => void;
  onStorage: () => void;
  onMoved: (text: string) => Promise<void>;
  onError: (error: unknown) => void;
}) {
  const { tab, onError } = props;
  return (
    <>
      <div className="settings-heading">
        <h1>Settings</h1>
      </div>
      <div className="settings-page">
        <nav className="tabs" aria-label="Settings">
          {(Object.keys(tabs) as SettingsTab[]).map((id) => (
            <button key={id} aria-pressed={tab === id} onClick={() => props.onTab(id)}>
              {tabs[id].name}
            </button>
          ))}
        </nav>
        <div>
          <p>{tabs[tab].text}</p>
          <div className="settings">
            {tab === "minecraft" && <MinecraftSettings onError={onError} />}
            {tab === "look" && <LookSettings />}
            {tab === "general" && (
              <GeneralSettings
                onStorage={props.onStorage}
                onMoved={props.onMoved}
                onError={onError}
              />
            )}
          </div>
        </div>
      </div>
    </>
  );
}
