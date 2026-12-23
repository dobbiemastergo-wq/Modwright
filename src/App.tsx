import { lazy, Suspense, useCallback, useEffect, useState } from "react";
import * as api from "./api";
import { AppUpdate } from "./AppUpdate";
import { CreatePack } from "./CreatePack";
import { FindPacks } from "./FindPacks";
import { Logo } from "./icons";
import { Library } from "./Library";
import { PackPage } from "./PackPage";
import { OpenedFile } from "./OpenedFile";
import * as packFiles from "./packFilesApi";
import { SettingsPage } from "./settings/SettingsPage";
import { UseCode } from "./UseCode";
import { useOpened } from "./useOpened";

// The 3D parts are large, so they load when someone opens this page.
const SkinsPage = lazy(() => import("./skins/SkinsPage"));

export interface Notice {
  text: string;
  bad?: boolean;
  /** Keep it on screen until it is closed. Problems always stay. */
  stay?: boolean;
}

type Page = "packs" | "skins" | "settings";

export function App() {
  const [packs, setPacks] = useState<api.Pack[] | null>(null);
  const [openId, setOpenId] = useState<string | null>(null);
  const [page, setPage] = useState<Page>("packs");
  const [finding, setFinding] = useState(false);
  const [creating, setCreating] = useState(false);
  const [usingCode, setUsingCode] = useState(false);
  const [notice, setNotice] = useState<Notice | null>(null);
  const [importing, setImporting] = useState<{ step: api.Step | null } | null>(null);

  /** The pack that a shortcut wants to play, until its page starts it. */
  const [toPlay, setToPlay] = useState<string | null>(null);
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

  async function importPack() {
    setImporting({ step: null });
    try {
      const imported = await packFiles.importPack((step) => setImporting({ step }));
      if (imported) {
        const { pack, note } = imported;
        await reload();
        setOpenId(pack.id);
        const text = `${pack.name} was imported`;
        setNotice(note ? { text: `${text}. ${note}`, stay: true } : { text });
      }
    } catch (error) {
      fail(error);
    } finally {
      setImporting(null);
    }
  }

  function go(to: Page) {
    setPage(to);
    setOpenId(null);
    setFinding(false);
  }

  useOpened((opened) => {
    if (opened.kind === "play") {
      go("packs");
      setOpenId(opened.id);
      setToPlay(opened.id);
      setShortcuts((count) => count + 1);
    } else {
      setFiles((all) => (all.includes(opened.path) ? all : [...all, opened.path]));
    }
  });

  useEffect(() => {
    if (!packs || !toPlay || packs.some((p) => p.id === toPlay)) return;
    setToPlay(null);
    fail("That pack isn't on this PC any more. You can delete its shortcut.");
  }, [packs, toPlay, fail]);

  const open = packs?.find((p) => p.id === openId);

  return (
    <>
      <header className="bar">
        <button className="brand" onClick={() => go("packs")}>
          <Logo />
          Packyard
        </button>
        <nav className="tabs">
          <button aria-pressed={page === "packs"} onClick={() => go("packs")}>
            Packs
          </button>
          <button aria-pressed={page === "skins"} onClick={() => go("skins")}>
            Skins
          </button>
          <button aria-pressed={page === "settings"} onClick={() => go("settings")}>
            Settings
          </button>
        </nav>
        <AppUpdate onError={fail} />
      </header>
      <main>
        {page === "skins" ? (
          <Suspense>
            <SkinsPage onNotice={setNotice} onError={fail} />
          </Suspense>
        ) : page === "settings" ? (
          <SettingsPage onError={fail} />
        ) : open ? (
          <PackPage
            key={`${open.id} ${shortcuts}`}
            pack={open}
            play={toPlay === open.id}
            onPlay={() => setToPlay(null)}
            onChange={update}
            onBack={() => setOpenId(null)}
            onDeleted={() => {
              setOpenId(null);
              void reload();
            }}
            onAdded={async (pack, text) => {
              await reload();
              setOpenId(pack.id);
              setNotice({ text });
            }}
            onNotice={setNotice}
            onError={fail}
          />
        ) : finding ? (
          <FindPacks
            onBack={() => setFinding(false)}
            onAdded={async (pack, text) => {
              await reload();
              setFinding(false);
              setOpenId(pack.id);
              setNotice({ text });
            }}
            onError={fail}
          />
        ) : (
          packs && (
            <Library
              packs={packs}
              importing={importing}
              onOpen={setOpenId}
              onCreate={() => setCreating(true)}
              onFind={() => setFinding(true)}
              onUseCode={() => setUsingCode(true)}
              onImport={() => void importPack()}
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
        <UseCode
          onClose={() => setUsingCode(false)}
          onAdded={async (pack) => {
            setUsingCode(false);
            await reload();
            setOpenId(pack.id);
            setNotice({ text: `${pack.name} was added to your packs` });
          }}
        />
      )}
      {files[0] && (
        <OpenedFile
          key={files[0]}
          path={files[0]}
          onClose={() => setFiles((all) => all.slice(1))}
          onAdded={async (pack, note) => {
            setFiles((all) => all.slice(1));
            await reload();
            go("packs");
            setOpenId(pack.id);
            const text = `${pack.name} was imported`;
            setNotice(note ? { text: `${text}. ${note}`, stay: true } : { text });
          }}
        />
      )}
      {notice && (
        <div className={`notice ${notice.bad ? "bad" : ""}`} role={notice.bad ? "alert" : "status"}>
          <span>{notice.text}</span>
          <button className="quiet" onClick={() => setNotice(null)}>
            Close
          </button>
        </div>
      )}
    </>
  );
}
