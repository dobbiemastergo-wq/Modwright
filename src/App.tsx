import { lazy, Suspense, useCallback, useEffect, useRef, useState } from "react";
import * as api from "./api";
import { AppUpdate } from "./AppUpdate";
import { CreatePack } from "./CreatePack";
import { Downloads } from "./downloads/DownloadList";
import { downloads } from "./downloads/downloads";
import { isActive } from "./downloads/queue";
import { FindPacks } from "./FindPacks";
import { Logo } from "./icons";
import { Library } from "./Library";
import { PackPage } from "./PackPage";
import { OpenedFile } from "./OpenedFile";
import { importedNotice, importPack } from "./packFilesApi";
import { SettingsPage, type SettingsTab } from "./settings/SettingsPage";
import { ScreenshotsPage } from "./storage/ScreenshotsPage";
import { StoragePage } from "./storage/StoragePage";
import { TrialQuestion, useTrials } from "./trying/Trials";
import { UseCode } from "./UseCode";
import { useOpened } from "./useOpened";

// The 3D parts are large, so they load when someone opens this page.
const SkinsPage = lazy(() => import("./skins/SkinsPage"));

export interface Notice {
  text: string;
  bad?: boolean;
  /** Keep it on screen until it is closed. Problems always stay. */
  stay?: boolean;
  action?: { text: string; run: () => void };
}

/** See `expectPack` in the app. */
export type ExpectPack = () => (pack: api.Pack, notice: Notice) => Promise<void>;

/** A pack, or one world in it by the name of its folder. */
export interface ToPlay {
  id: string;
  world: string | null;
}

type Page = "packs" | "skins" | "screenshots" | "settings" | "storage";

export function App() {
  const [packs, setPacks] = useState<api.Pack[] | null>(null);
  const [openId, setOpenId] = useState<string | null>(null);
  const [page, setPage] = useState<Page>("packs");
  const [settingsTab, setSettingsTab] = useState<SettingsTab>("minecraft");
  const [finding, setFinding] = useState(false);
  const [creating, setCreating] = useState(false);
  const [usingCode, setUsingCode] = useState(false);
  const [notice, setNotice] = useState<Notice | null>(null);

  /** What a shortcut wants to play, until its page starts it. */
  const [toPlay, setToPlay] = useState<ToPlay | null>(null);
  const [shortcuts, setShortcuts] = useState(0);
  const [files, setFiles] = useState<string[]>([]);

  const fail = useCallback((error: unknown) => setNotice({ text: String(error), bad: true }), []);

  const reload = useCallback(async () => {
    try {
      const list = await api.listPacks();
      setPacks(list.packs);
      if (list.unreadable.length) {
        fail(
          `${list.unreadable.length} pack(s) couldn't be read and aren't shown. Their files are still on your PC.`,
        );
      }
    } catch (error) {
      setPacks([]);
      fail(error);
    }
  }, [fail]);

  useEffect(() => {
    void reload();
  }, [reload]);

  useEffect(() => {
    downloads.onFailure = fail;
  }, [fail]);

  // Counts what the player does, to know if they are only waiting.
  const actions = useRef(0);
  useEffect(() => {
    const count = () => void actions.current++;
    const events = ["pointerdown", "keydown"] as const;
    for (const event of events) window.addEventListener(event, count, true);
    return () => {
      for (const event of events) window.removeEventListener(event, count, true);
    };
  }, []);

  /**
   * Called when work starts that makes a new pack. Returns what to do with that
   * pack: open it if the player only waited, or else just say that it's there.
   */
  const expectPack = useCallback(() => {
    const before = actions.current;
    return async (pack: api.Pack, notice: Notice) => {
      await reload();
      const show = () => {
        setPage("packs");
        setFinding(false);
        setOpenId(pack.id);
      };
      const more = downloads.jobs.filter((job) => isActive(job) && !job.task.pack).length > 1;
      if (actions.current === before && !more) {
        show();
        setNotice(notice);
      } else {
        setNotice({ ...notice, action: { text: `Open ${pack.name}`, run: show } });
      }
    };
  }, [reload]);

  // Good news goes away by itself.
  useEffect(() => {
    if (!notice || notice.bad || notice.stay) return;
    const timer = setTimeout(() => setNotice(null), 6000);
    return () => clearTimeout(timer);
  }, [notice]);

  const update = useCallback(
    (pack: api.Pack) => setPacks((all) => all?.map((p) => (p.id === pack.id ? pack : p)) ?? null),
    [],
  );

  function chooseImport() {
    const arrived = expectPack();
    downloads.run({
      label: "Importing a pack",
      // There is nothing to show while the player still chooses a file.
      hide: "until step",
      work: importPack,
      done: (imported) => imported && arrived(imported.pack, importedNotice(imported)),
    });
  }

  function go(to: Page) {
    setPage(to);
    setOpenId(null);
    setFinding(false);
  }

  const trials = useTrials(packs, fail);
  useOpened((opened) => {
    if (opened.kind === "play") {
      go("packs");
      setOpenId(opened.id);
      setToPlay(opened);
      setShortcuts((count) => count + 1);
    } else {
      setFiles((all) => (all.includes(opened.path) ? all : [...all, opened.path]));
    }
  });

  useEffect(() => {
    if (!packs || !toPlay || packs.some((p) => p.id === toPlay.id)) return;
    setToPlay(null);
    fail("That pack isn't on this PC any more. You can delete its shortcut.");
  }, [packs, toPlay, fail]);

  const open = packs?.find((p) => p.id === openId);

  return (
    <>
      <header className="bar">
        <button className="brand" aria-label="Packyard" onClick={() => go("packs")}>
          <Logo />
          <span className="wide">Packyard</span>
        </button>
        <nav className="tabs">
          <button aria-pressed={page === "packs"} onClick={() => go("packs")}>
            Packs
          </button>
          <button aria-pressed={page === "skins"} onClick={() => go("skins")}>
            Skins
          </button>
          <button aria-pressed={page === "screenshots"} onClick={() => go("screenshots")}>
            Screenshots
          </button>
          <button
            aria-pressed={page === "settings" || page === "storage"}
            onClick={() => go("settings")}
          >
            Settings
          </button>
        </nav>
        <AppUpdate onError={fail} />
        <Downloads
          packs={packs ?? []}
          onOpen={(id) => {
            go("packs");
            setOpenId(id);
          }}
        />
      </header>
      <main>
        {page === "skins" ? (
          <Suspense>
            <SkinsPage onNotice={setNotice} onError={fail} />
          </Suspense>
        ) : page === "screenshots" ? (
          <ScreenshotsPage packs={packs ?? []} onNotice={setNotice} onError={fail} />
        ) : page === "storage" ? (
          <StoragePage onBack={() => go("settings")} onNotice={setNotice} onError={fail} />
        ) : page === "settings" ? (
          <SettingsPage
            tab={settingsTab}
            onTab={setSettingsTab}
            onStorage={() => go("storage")}
            onError={fail}
          />
        ) : open ? (
          <PackPage
            key={`${open.id} ${shortcuts}`}
            pack={open}
            trials={trials}
            play={toPlay?.id === open.id ? toPlay : null}
            onPlay={() => setToPlay(null)}
            onChange={update}
            onBack={() => setOpenId(null)}
            onDeleted={() => {
              setOpenId(null);
              void reload();
            }}
            expectPack={expectPack}
            onNotice={setNotice}
            onError={fail}
          />
        ) : finding ? (
          <FindPacks
            onBack={() => setFinding(false)}
            expectPack={expectPack}
            onError={fail}
          />
        ) : (
          packs && (
            <Library
              packs={packs}
              onOpen={setOpenId}
              onCreate={() => setCreating(true)}
              onFind={() => setFinding(true)}
              onUseCode={() => setUsingCode(true)}
              onImport={chooseImport}
              onCopied={async (pack) => {
                await reload();
                setNotice({ text: `${pack.name} was made` });
              }}
              onNotice={setNotice}
              onError={fail}
            />
          )
        )}
      </main>
      {creating && (
        <CreatePack
          onClose={() => setCreating(false)}
          onCreated={async (pack) => {
            setCreating(false);
            await reload();
            setOpenId(pack.id);
          }}
        />
      )}
      {usingCode && (
        <UseCode onClose={() => setUsingCode(false)} expectPack={expectPack} />
      )}
      {packs && (
        <TrialQuestion
          packs={packs}
          trials={trials}
          onChange={update}
          onNotice={setNotice}
          onError={fail}
        />
      )}
      {files[0] && (
        <OpenedFile
          key={files[0]}
          path={files[0]}
          onClose={() => setFiles((all) => all.slice(1))}
          expectPack={expectPack}
        />
      )}
      {notice && (
        <div className={`notice ${notice.bad ? "bad" : ""}`} role={notice.bad ? "alert" : "status"}>
          <span>{notice.text}</span>
          {notice.action && (
            <button
              onClick={() => {
                setNotice(null);
                notice.action?.run();
              }}
            >
              {notice.action.text}
            </button>
          )}
          <button className="quiet" onClick={() => setNotice(null)}>
            Close
          </button>
        </div>
      )}
    </>
  );
}
