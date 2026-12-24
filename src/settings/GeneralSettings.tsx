import { explainCrashes, explainsCrashes } from "../crash/api";
import { About } from "./About";
import { Check, Setting } from "./controls";
import { LinksSetting, PackFilesSetting } from "./desktop";
import { PacksFolderSetting } from "./PacksFolderSetting";
import { useSaved } from "./useSaved";

/** What Packyard itself does. */
export function GeneralSettings(props: {
  onStorage: () => void;
  onMoved: (text: string) => Promise<void>;
  onError: (error: unknown) => void;
}) {
  const [explains, setExplains] = useSaved(explainsCrashes, explainCrashes, props.onError);

  return (
    <>
      <About onError={props.onError} />
      <Setting title="Crashes" text="After a crash, see what went wrong and how to fix it.">
        {explains !== null && (
          <Check label="Explain crashes" checked={explains} onChange={setExplains} />
        )}
      </Setting>
      <PackFilesSetting onError={props.onError} />
      <LinksSetting onError={props.onError} />
      <PacksFolderSetting onMoved={props.onMoved} onError={props.onError} />
      <Setting title="Storage" text="See what takes up space, and delete old backups.">
        <div className="buttons">
          <button onClick={props.onStorage}>Open storage</button>
        </div>
      </Setting>
    </>
  );
}
