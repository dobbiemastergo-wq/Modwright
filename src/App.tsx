import { useCallback, useEffect, useState } from "react";
import * as api from "./api";
import { CreatePack } from "./CreatePack";
import { FindPacks } from "./FindPacks";
import { Logo } from "./icons";
import { Library } from "./Library";
import { PackPage } from "./PackPage";

export interface Notice {
  text: string;
  bad?: boolean;
  /** Keep it on screen until it is closed. Problems always stay. */
  stay?: boolean;
}

export function App() {
  const [packs, setPacks] = useState<api.Pack[] | null>(null);
  const [openId, setOpenId] = useState<string | null>(null);
  const [finding, setFinding] = useState(false);
  const [creating, setCreating] = useState(false);
  const [notice, setNotice] = useState<Notice | null>(null);
  const [importing, setImporting] = useState<{ step: api.Step | null } | null>(null);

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
      const pack = await api.importPack((step) => setImporting({ step }));
      if (pack) {
        await reload();
        setOpenId(pack.id);
        setNotice({ text: `${pack.name} was imported` });
      }
    } catch (error) {
      fail(error);
    } finally {
      setImporting(null);
    }
  }

  function goHome() {
    setOpenId(null);
    setFinding(false);
  }

  const open = packs?.find((p) => p.id === openId);

  return (
    <>
      <header className="bar">
        <button className="brand" onClick={goHome}>
          <Logo />
          Modwright
        </button>
      </header>
      <main>
        {open ? (
          <PackPage
            key={open.id}
            pack={open}
            onChange={update}
            onBack={() => setOpenId(null)}
            onDeleted={() => {
              setOpenId(null);
              void reload();
            }}
            onNotice={setNotice}
            onError={fail}
          />
        ) : finding ? (
          <FindPacks
            onBack={goHome}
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
