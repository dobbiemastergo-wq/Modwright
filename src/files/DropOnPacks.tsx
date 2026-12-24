import { getCurrentWebview } from "@tauri-apps/api/webview";
import { useEffect, useRef, useState } from "react";
import type { Notice } from "../App";
import type { Pack } from "../api";
import { Glyph } from "../icons";
import { useMaps } from "../worlds/useMaps";
import "./files.css";
import { useAddFiles } from "./useFiles";

interface Messages {
  onChange: (pack: Pack) => void;
  onOpen: (id: string) => void;
  onNotice: (notice: Notice) => void;
  onError: (error: unknown) => void;
}

/** Where a pack is on the screen, by the `data-pack` of what shows it. */
function packAt(packs: Pack[], x: number, y: number) {
  const shown = document.elementFromPoint(x, y)?.closest<HTMLElement>("[data-pack]");
  const pack = packs.find((p) => p.id === shown?.dataset.pack);
  return shown && pack ? { pack, place: shown.getBoundingClientRect() } : null;
}

/** Lets the player drag maps, mods and such onto a pack in the library. */
export function DropOnPacks({ packs, ...messages }: { packs: Pack[] } & Messages) {
  const [dragging, setDragging] = useState(false);
  const [over, setOver] = useState<ReturnType<typeof packAt>>(null);
  const [dropped, setDropped] = useState<{ pack: Pack; files: string[]; key: number } | null>(null);
  const latest = useRef(packs);
  latest.current = packs;

  useEffect(() => {
    const listening = getCurrentWebview().onDragDropEvent(({ payload }) => {
      const free = !document.querySelector("dialog[open]");
      if (payload.type === "leave" || !free) {
        setDragging(false);
        setOver(null);
        return;
      }
      const { x, y } = payload.position;
      const scale = window.devicePixelRatio;
      const found = packAt(latest.current, x / scale, y / scale);
      if (payload.type === "enter") setDragging(payload.paths.length > 0);
      if (payload.type !== "drop") return setOver(found);
      setDragging(false);
      setOver(null);
      if (found && payload.paths.length) {
        setDropped({ pack: found.pack, files: payload.paths, key: Date.now() });
      }
    });
    return () => void listening.then((stop) => stop());
  }, []);

  return (
    <>
      {dragging && over && (
        <div
          className="drop-files on-pack"
          style={{
            left: over.place.left,
            top: over.place.top,
            width: over.place.width,
            height: over.place.height,
          }}
        >
          <p>
            <Glyph name="import" />
            Add to {over.pack.name}
          </p>
        </div>
      )}
      {dragging && !over && <div className="notice">Drop it on a pack to add it there</div>}
      {dropped && (
        <Dropped key={dropped.key} pack={dropped.pack} files={dropped.files} {...messages} />
      )}
    </>
  );
}

function Dropped({ pack, files, ...messages }: { pack: Pack; files: string[] } & Messages) {
  const adding = useAddFiles({ pack, ...messages });
  const maps = useMaps({
    pack,
    onOthers: (others) => void adding.add(others),
    action: { text: `Open ${pack.name}`, run: () => messages.onOpen(pack.id) },
    onAdded: () => {},
    onNotice: messages.onNotice,
    onError: messages.onError,
  });
  const started = useRef(false);
  useEffect(() => {
    if (started.current) return;
    started.current = true;
    maps.drop(files);
  });
  return maps.question;
}
