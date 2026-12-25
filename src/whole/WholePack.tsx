import { useEffect, useState } from "react";
import type { Notice } from "../App";
import type { Pack } from "../api";
import { Glyph } from "../icons";
import { Chosen } from "../ui";
import { type NewerVersions, newerVersions } from "./api";
import { type Task, WholeDialog } from "./WholeDialog";
import { offer } from "./words";
import "./whole.css";

/** Updating the whole modpack at once, and comparing it with a friend's. */
export function WholePack(props: {
  pack: Pack;
  disabled: boolean;
  onChange: (pack: Pack) => void;
  onNotice: (notice: Notice) => void;
}) {
  const { pack } = props;
  const [newer, setNewer] = useState<NewerVersions | null>(null);
  const [version, setVersion] = useState("");
  const [task, setTask] = useState<Task | null>(null);

  // Without internet the rest of the page still works, so a failure isn't shown.
  useEffect(() => {
    let current = true;
    setNewer(null);
    newerVersions(pack.id).then(
      (found) => {
        if (!current) return;
        setNewer(found);
        setVersion(found?.best ?? found?.versions[0]?.id ?? "");
      },
      () => {},
    );
    return () => {
      current = false;
    };
  }, [pack.id, pack.version]);

  const chosen = newer?.versions.find((v) => v.id === version);
  const { title, text } = offer(pack.name, newer, chosen);
  return (
    <section className="whole">
      <div className="whole-text">
        <h2>{title}</h2>
        {text && <p>{text}</p>}
      </div>
      <div className="buttons">
        {newer && newer.versions.length > 1 && (
          <select
            aria-label="Modpack version"
            value={version}
            onChange={(e) => setVersion(e.target.value)}
          >
            <Chosen />
            {newer.versions.map((v) => (
              <option key={v.id} value={v.id}>
                {v.number} for {v.minecraft.join(", ")}
                {!v.is_release && " (test version)"}
              </option>
            ))}
          </select>
        )}
        {chosen && (
          <button
            className={chosen.is_release ? "primary" : undefined}
            disabled={props.disabled}
            onClick={() => setTask({ kind: "modrinth", version: chosen.id, test: !chosen.is_release })}
          >
            See what changes
          </button>
        )}
        <button disabled={props.disabled} onClick={() => setTask({ kind: "friend" })}>
          <Glyph name="import" />
          Update from a friend
        </button>
        <button disabled={props.disabled} onClick={() => setTask({ kind: "compare" })}>
          <Glyph name="player" />
          Compare with a friend
        </button>
      </div>
      {task && (
        <WholeDialog
          pack={pack}
          task={task}
          onClose={() => setTask(null)}
          onDone={(updated, notice) => {
            props.onChange(updated);
            props.onNotice(notice);
          }}
        />
      )}
    </section>
  );
}
