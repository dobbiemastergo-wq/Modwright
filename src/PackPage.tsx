import { useEffect, useLayoutEffect, useRef, useState } from "react";
import type { ExpectPack, Notice } from "./App";
import * as api from "./api";
import { ChangeVersion } from "./ChangeVersion";
import { Cover } from "./Cover";
import { neededBy } from "./contentApi";
import { downloads } from "./downloads/downloads";
import { ExportPack } from "./ExportPack";
import { DropFiles } from "./files/DropFiles";
import { useAddFiles, useByHand } from "./files/useFiles";
import { FindMods } from "./FindMods";
import { HistoryPage } from "./history/HistoryPage";
import { Glyph } from "./icons";
import { rememberPack } from "./lastPack";
import { MakeFaster } from "./MakeFaster";
import { MissingFiles } from "./MissingFiles";
import { ModPage, type Viewing } from "./modPage/ModPage";
import { PackContents } from "./PackContents";
import { PlayButton } from "./PlayButton";
import { PackServers } from "./servers/Servers";
import { PackSettings } from "./settings/PackSettings";
import { SharePack } from "./SharePack";
import { Confirm } from "./ui";
import { CrashReport, GoBack, Updates, useUpdates } from "./Updates";
import { WholePack } from "./whole/WholePack";

export function PackPage(props: {
  pack: api.Pack;
  onChange: (pack: api.Pack) => void;
  onBack: () => void;
  onDeleted: () => void;
  expectPack: ExpectPack;
  onNotice: (notice: Notice) => void;
  onError: (error: unknown) => void;
}) {
  const { pack } = props;
  const [tab, setTab] = useState<
    "mods" | "find" | "updates" | "servers" | "history" | "settings"
  >(pack.files.length || pack.loader === "vanilla" ? "mods" : "find");
  const [removing, setRemoving] = useState<api.PackFile | null>(null);
  const [deleting, setDeleting] = useState(false);
  const [sharing, setSharing] = useState(false);

  const [viewing, setViewing] = useState<Viewing | null>(null);
  const scrolled = useRef(0);
  function open(page: Viewing) {
    scrolled.current = window.scrollY;
    setViewing(page);
  }
  // A page starts at its top, and going back returns to the same place in the list.
  useLayoutEffect(() => {
    window.scrollTo(0, viewing ? 0 : scrolled.current);
  }, [viewing]);

  const updates = useUpdates(props);
  const adding = useAddFiles(props);
  useByHand(props);

  useEffect(() => rememberPack(pack.id), [pack.id]);

  async function remove(file: api.PackFile) {
    setRemoving(null);
    try {
      props.onChange(await api.removeFile(pack.id, file.path));
      props.onNotice({ text: `${file.title} was moved to the Recycle Bin` });
    } catch (error) {
      props.onError(error);
    }
  }

  async function deletePack() {
    setDeleting(false);
    try {
      await downloads.cancelAll(pack.id);
      await api.deletePack(pack.id);
      props.onDeleted();
    } catch (error) {
      props.onError(error);
    }
  }

  const dependents = removing ? neededBy(pack, removing).map((f) => f.title) : [];

  return (
    // The rest is hidden behind a mod's page, not gone, so a search is still there afterwards.
    <div className={viewing ? "behind-page" : undefined}>
      {viewing && (
        <ModPage
          pack={pack}
          viewing={viewing}
          onChange={props.onChange}
          onRemove={setRemoving}
          onBack={() => setViewing(null)}
          onNotice={props.onNotice}
          onError={props.onError}
        />
      )}
      <button className="quiet back" onClick={props.onBack}>
        <Glyph name="back" />
        Your packs
      </button>
      <section className={`feature compact ${pack.files.length ? "small" : ""}`}>
        <Cover id={pack.id} />
        <div className="feature-body">
          <div>
            <h1>{pack.name}</h1>
            <div className="pack-version">
              <p>
                Minecraft {pack.minecraft} · {api.loaderNames[pack.loader]} {pack.loader_version}
              </p>
              <ChangeVersion
                pack={pack}
                onChange={props.onChange}
                expectPack={props.expectPack}
                onNotice={props.onNotice}
              />
            </div>
          </div>
          <div className="buttons">
            <button className="quiet big" onClick={() => setDeleting(true)}>
              Delete
            </button>
            <button className="big" onClick={() => setSharing(true)}>
              <Glyph name="share" />
              Share
            </button>
            <ExportPack pack={pack} onNotice={props.onNotice} onError={props.onError} />
            <PlayButton pack={pack} onNotice={props.onNotice} onError={props.onError} />
          </div>
        </div>
      </section>

      <CrashReport updates={updates} />
      <MissingFiles
        pack={pack}
        onChange={props.onChange}
        onNotice={props.onNotice}
        onError={props.onError}
      />

      <div className="tabs pack-tabs">
        <button aria-pressed={tab === "mods"} onClick={() => setTab("mods")}>
          In this pack ({pack.files.length})
        </button>
        <button aria-pressed={tab === "find"} onClick={() => setTab("find")}>
          Add more
        </button>
        <button aria-pressed={tab === "updates"} onClick={() => setTab("updates")}>
          Updates
        </button>
        <button aria-pressed={tab === "servers"} onClick={() => setTab("servers")}>
          Servers
        </button>
        <button aria-pressed={tab === "history"} onClick={() => setTab("history")}>
          Worlds and logs
        </button>
        <button aria-pressed={tab === "settings"} onClick={() => setTab("settings")}>
          Pack settings
        </button>
      </div>

      {tab === "settings" ? (
        <PackSettings pack={pack} onChange={props.onChange} onError={props.onError} />
      ) : tab === "servers" ? (
        <PackServers pack={pack} onNotice={props.onNotice} onError={props.onError} />
      ) : tab === "history" ? (
        <HistoryPage pack={pack} onNotice={props.onNotice} onError={props.onError} />
      ) : tab === "updates" ? (
        <>
          <WholePack
            pack={pack}
            disabled={updates.busy !== undefined}
            onChange={(changed) => {
              props.onChange(changed);
              void updates.refresh();
            }}
            onNotice={props.onNotice}
          />
          <Updates pack={pack} updates={updates} />
        </>
      ) : tab === "find" ? (
        <FindMods
          pack={pack}
          onChange={props.onChange}
          onRemove={setRemoving}
          onOpen={open}
          onNotice={props.onNotice}
          onError={props.onError}
        />
      ) : (
        <PackContents
          pack={pack}
          onChange={props.onChange}
          onRemove={setRemoving}
          onFind={() => setTab("find")}
          tools={
            <>
              <button disabled={adding.busy} onClick={() => void adding.choose()}>
                <Glyph name="import" />
                {adding.busy ? "Adding…" : "Add files"}
              </button>
              {pack.loader !== "vanilla" && (
                <MakeFaster
                  pack={pack}
                  onChange={props.onChange}
                  onBackup={() => void updates.refresh()}
                  onNotice={props.onNotice}
                />
              )}
            </>
          }
          onOpen={open}
          onNotice={props.onNotice}
          onError={props.onError}
        />
      )}

      <DropFiles pack={pack} onDrop={(files) => void adding.add(files)} />
      <GoBack pack={pack} updates={updates} />
      {sharing && <SharePack pack={pack} onClose={() => setSharing(false)} />}
      {removing && (
        <Confirm
          title={`Remove ${removing.title}?`}
          text={
            dependents.length
              ? `${dependents.join(", ")} won't work without it.`
              : "Nothing else in this pack says it needs it."
          }
          action="Remove"
          onConfirm={() => void remove(removing)}
          onClose={() => setRemoving(null)}
        />
      )}
      {deleting && (
        <Confirm
          title={`Delete ${pack.name}?`}
          text="The whole pack moves to the Recycle Bin, so you can still get it back."
          action="Delete pack"
          onConfirm={() => void deletePack()}
          onClose={() => setDeleting(false)}
        />
      )}
    </div>
  );
}
