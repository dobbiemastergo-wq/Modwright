import { useCallback, useEffect, useState } from "react";
import * as desktop from "../desktopApi";
import { Setting } from "./controls";

/** Asks Windows again when the player comes back, as it can change there too. */
function useFromWindows(ask: () => Promise<boolean>) {
  const [answer, setAnswer] = useState<boolean | null>(null);
  const refresh = useCallback(() => ask().then(setAnswer, () => {}), [ask]);
  useEffect(() => {
    const look = () => void refresh();
    look();
    window.addEventListener("focus", look);
    return () => window.removeEventListener("focus", look);
  }, [refresh]);
  return [answer, refresh] as const;
}

/** Adds or removes a shortcut to a pack, or to one world in it. */
export function ShortcutButton(props: {
  id: string;
  world?: string;
  onError: (error: unknown) => void;
}) {
  const { id, world } = props;
  const [has, refresh] = useFromWindows(
    useCallback(() => desktop.hasShortcut(id, world), [id, world]),
  );
  const change = () =>
    (has ? desktop.removeShortcut(id, world) : desktop.addShortcut(id, world))
      .catch(props.onError)
      .then(refresh);
  return (
    <button disabled={has === null} onClick={() => void change()}>
      {has ? "Remove from desktop" : "Add to desktop"}
    </button>
  );
}

export function ShortcutSetting(props: { id: string; onError: (error: unknown) => void }) {
  return (
    <Setting title="Desktop shortcut" text="Opens Packyard and plays this pack.">
      <div className="buttons">
        <ShortcutButton {...props} />
      </div>
    </Setting>
  );
}

/** Something that Windows opens with one app, which can be Packyard. */
function OpensSetting(props: {
  title: string;
  text: string;
  /** Said when it is Packyard. */
  done: string;
  /** What to look for in the settings of Windows. */
  search: string;
  ask: () => Promise<boolean>;
  take: () => Promise<boolean>;
  onError: (error: unknown) => void;
}) {
  const [ours, refresh] = useFromWindows(props.ask);
  const [inWindows, setInWindows] = useState(false);

  async function choose() {
    try {
      setInWindows(!(await props.take()));
    } catch (error) {
      props.onError(error);
    }
    await refresh();
  }

  return (
    <Setting title={props.title} text={props.text}>
      {ours ? (
        <p>{props.done}</p>
      ) : (
        <>
          <div className="buttons">
            <button disabled={ours === null} onClick={() => void choose()}>
              Open them with Packyard
            </button>
          </div>
          {inWindows && (
            <p>
              Another app was chosen in Windows. In the settings that just opened, search for{" "}
              {props.search} and choose Packyard.
            </p>
          )}
        </>
      )}
    </Setting>
  );
}

export const PackFilesSetting = (props: { onError: (error: unknown) => void }) => (
  <OpensSetting
    {...props}
    title="Pack files"
    text="What opens when you double-click an .mrpack file."
    done="Packyard opens them, and shows what's inside first."
    search=".mrpack"
    ask={desktop.opensPackFiles}
    take={desktop.openPackFiles}
  />
);

export const LinksSetting = (props: { onError: (error: unknown) => void }) => (
  <OpensSetting
    {...props}
    title="Install buttons on Modrinth"
    text="What opens when you install something from modrinth.com."
    done="Packyard opens, and shows what it is first."
    search="modrinth"
    ask={desktop.opensLinks}
    take={desktop.openLinks}
  />
);
