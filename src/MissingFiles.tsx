import { useEffect, useRef, useState } from "react";
import type { Notice } from "./App";
import { loaderNames, type Pack } from "./api";
import * as api from "./packFilesApi";
import { Icon } from "./ui";
import "./packFiles.css";

const LOOK_EVERY = 2000;

/** What the player has to download from CurseForge. Modwright does the rest. */
export function MissingFiles(props: {
  pack: Pack;
  onChange: (pack: Pack) => void;
  onNotice: (notice: Notice) => void;
  onError: (error: unknown) => void;
}) {
  const { pack, onError } = props;
  const [missing, setMissing] = useState<api.Missing[]>([]);
  /** Downloads count from the first page that was opened. */
  const [opened, setOpened] = useState<{ since: number; page: string } | null>(null);
  const latest = useRef(props);
  useEffect(() => {
    latest.current = props;
  });

  useEffect(() => {
    api.missingFiles(pack.id).then(setMissing, onError);
  }, [pack.id, onError]);

  function take(found: api.Collected) {
    if (!found.added.length) return;
    setMissing(found.missing);
    latest.current.onChange(found.pack);
    latest.current.onNotice({ text: `${found.added.join(", ")} was added` });
  }

  const waiting = opened !== null && missing.length > 0;
  useEffect(() => {
    if (!waiting || !opened) return;
    let stopped = false;
    let timer: ReturnType<typeof setTimeout>;
    async function look() {
      try {
        const found = await api.collectDownloads(pack.id, opened!.since, opened!.page);
        if (!stopped) take(found);
      } catch (error) {
        // Asking again would only repeat the same problem.
        if (!stopped) {
          setOpened(null);
          latest.current.onError(error);
        }
        return;
      }
      if (!stopped) timer = setTimeout(() => void look(), LOOK_EVERY);
    }
    timer = setTimeout(() => void look(), LOOK_EVERY);
    return () => {
      stopped = true;
      clearTimeout(timer);
    };
  }, [waiting, opened, pack.id]);

  async function open(page: string) {
    setOpened((now) => ({ since: now?.since ?? Date.now(), page }));
    await api.openMissing(pack.id, page).catch(onError);
  }

  async function choose(page: string) {
    try {
      const found = await api.chooseDownload(pack.id, page);
      if (found) take(found);
    } catch (error) {
      onError(error);
    }
  }

  if (!missing.length) return null;
  return (
    <section className="missing" aria-label="Missing from this pack">
      <h2>{missing.length === 1 ? "1 file is missing" : `${missing.length} files are missing`}</h2>
      <p>
        Modwright couldn't find {missing.length === 1 ? "it" : "them"} on Modrinth. Open each page
        and download the file for Minecraft {pack.minecraft} and {loaderNames[pack.loader]}.
        Modwright adds it from your Downloads folder by itself.
      </p>
      <ul className="list">
        {missing.map((m) => {
          const name = m.name ?? `Project ${m.page.split("/").pop()}`;
          return (
            <li key={m.page}>
              <Icon url={null} title={name} />
              <div className="what">
                <strong>{name}</strong>
                <span>
                  {opened?.page === m.page ? "Waiting for your download" : "Not in the pack yet"}
                </span>
              </div>
              <button
                className="quiet"
                aria-label={`Skip ${name}`}
                onClick={() => void api.skipMissing(pack.id, m.page).then(setMissing, onError)}
              >
                Skip
              </button>
              <button
                className="quiet"
                aria-label={`Choose the file for ${name}`}
                onClick={() => void choose(m.page)}
              >
                Choose file
              </button>
              <button aria-label={`Open the page of ${name}`} onClick={() => void open(m.page)}>
                Open page
              </button>
            </li>
          );
        })}
      </ul>
    </section>
  );
}
