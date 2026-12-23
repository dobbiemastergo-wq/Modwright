import { useEffect, useState } from "react";
import type { Notice } from "../App";
import type { Pack } from "../api";
import { Glyph } from "../icons";
import { type NewerVersions, newerVersions } from "./api";
import { type Task, WholeDialog } from "./WholeDialog";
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
  return (
    <section className="whole">
      <div className="whole-text">
        <h2>
          {newer?.best && chosen
            ? `${pack.name} ${chosen.number} is out`
            : newer
              ? "This modpack is up to date"
              : "Play the same pack as your friends"}
        </h2>
        <p>
          {chosen
            ? "Your worlds, your settings and the mods you added stay."
            : "Get a friend's newest version, or see which mods differ."}
        </p>
      </div>
      <div className="buttons">
        {newer && newer.versions.length > 1 && (
          <select
            aria-label="Modpack version"
            value={version}
            onChange={(e) => setVersion(e.target.value)}
          >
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
            className="primary"
            disabled={props.disabled}
            onClick={() => setTask({ kind: "modrinth", version: chosen.id })}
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
            setTask(null);
            props.onChange(updated);
            props.onNotice(notice);
          }}
        />
      )}
    </section>
  );
}
