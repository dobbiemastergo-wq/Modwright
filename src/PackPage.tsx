import { useEffect, useState } from "react";
import type { Notice } from "./App";
import * as api from "./api";
import { ChangeVersion } from "./ChangeVersion";
import { Cover } from "./Cover";
import { isOn, kindOf, neededBy } from "./contentApi";
import { CulpritOffer, CulpritSearch, useSearch } from "./culprit/FindCulprit";
import { ExportPack } from "./ExportPack";
import { FindMods } from "./FindMods";
import { HistoryPage } from "./history/HistoryPage";
import { Glyph } from "./icons";
import { rememberPack } from "./lastPack";
import { MakeFaster } from "./MakeFaster";
import { MissingFiles } from "./MissingFiles";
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
  /** There is a new pack that should be opened. */
  onAdded: (pack: api.Pack, text: string) => void;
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

  const updates = useUpdates(props);
  const searching = useSearch(pack.id, props.onError);
  const { search } = searching;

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
      await api.deletePack(pack.id);
      props.onDeleted();
    } catch (error) {
      props.onError(error);
    }
  }

  const dependents = removing ? neededBy(pack, removing).map((f) => f.title) : [];

  return (
    <>
      <button className="quiet back" onClick={props.onBack}>
        <Glyph name="back" />
        Your packs
      </button>
      <section className="feature compact">
        <Cover id={pack.id} />
        <div className="feature-body">
          <div>
            <h1>{pack.name}</h1>
            <div className="pack-version">
              <p>
                Minecraft {pack.minecraft} · {api.loaderNames[pack.loader]} {pack.loader_version}
              </p>
              {!search && (
                <ChangeVersion
                  pack={pack}
                  onChange={props.onChange}
                  onAdded={props.onAdded}
                  onNotice={props.onNotice}
                />
              )}
            </div>
          </div>
          {/* While a broken mod is being found, part of the pack is set aside. */}
          {!search && (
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
          )}
        </div>
      </section>

      {search ? (
        <CulpritSearch
          pack={pack}
          search={search}
          searching={searching}
          onChange={props.onChange}
          onNotice={props.onNotice}
          onError={props.onError}
        />
      ) : (
        <>
          <CrashReport updates={updates} />
          <MissingFiles
            pack={pack}
            onChange={props.onChange}
            onNotice={props.onNotice}
            onError={props.onError}
          />

          <div className="tabs">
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
            {pack.loader !== "vanilla" && (
              <MakeFaster
                pack={pack}
                onChange={props.onChange}
                onBackup={() => void updates.refresh()}
                onNotice={props.onNotice}
              />
            )}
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
                disabled={updates.busy !== null}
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
              onNotice={props.onNotice}
              onError={props.onError}
            />
          ) : (
            <>
              {pack.files.some((f) => kindOf(f) === "mod" && isOn(f)) && (
                <CulpritOffer pack={pack} searching={searching} />
              )}
              <PackContents
                pack={pack}
                onChange={props.onChange}
                onRemove={setRemoving}
                onFind={() => setTab("find")}
                onNotice={props.onNotice}
                onError={props.onError}
              />
            </>
          )}
        </>
      )}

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
    </>
  );
}
