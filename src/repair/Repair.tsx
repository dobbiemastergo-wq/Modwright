import { useEffect, useRef, useState } from "react";
import type { Notice } from "../App";
import type { Pack, PackFile } from "../api";
import { downloads, useJob, waitingFor } from "../downloads/downloads";
import { Setting } from "../settings/controls";
import { Icon, Status } from "../ui";
import * as api from "./api";
import "./repair.css";

interface Props {
  pack: Pack;
  onChange: (pack: Pack) => void;
  onNotice: (notice: Notice) => void;
  onError: (error: unknown) => void;
}

const files = (count: number) => (count === 1 ? "1 file" : `${count} files`);

/** Checking a pack goes on when another tab is opened, and its result stays. */
export function useRepair({ pack, onChange, onNotice, onError }: Props) {
  const job = useJob("repair", pack.id);
  const [result, setResult] = useState<api.Repaired | null>(null);

  function start() {
    setResult(null);
    downloads.run({
      label: `Checking ${pack.name}`,
      pack,
      key: "repair",
      work: (onStep) => api.repairPack(pack.id, onStep),
      done: (found) => {
        onChange(found.pack);
        setResult(found);
        const { repaired, left } = found;
        if (left.length) {
          onNotice({ text: `${files(left.length)} in ${pack.name} couldn't be repaired`, bad: true });
        } else if (repaired.length) {
          onNotice({ text: `Repaired ${files(repaired.length)} in ${pack.name}` });
        }
      },
    });
  }

  async function replace(file: api.Broken) {
    try {
      const changed = await api.replaceFile(pack.id, file.path);
      if (!changed) return;
      onChange(changed);
      setResult(
        (old) =>
          old && {
            ...old,
            left: old.left.filter((f) => f.path !== file.path),
            repaired: [...old.repaired, file],
          },
      );
    } catch (error) {
      onError(error);
    }
  }

  return { job, result, start, replace };
}

export function RepairSetting(props: {
  pack: Pack;
  repair: ReturnType<typeof useRepair>;
  onRemove: (file: PackFile) => void;
}) {
  const { pack, repair } = props;
  const { job, result } = repair;
  // One that was removed in the meantime is no longer a problem.
  const left = result?.left.flatMap((broken) => {
    const file = pack.files.find((f) => f.path === broken.path);
    return file ? [{ broken, file }] : [];
  });
  const repaired = result?.repaired ?? [];
  const list = useRef<HTMLUListElement>(null);
  const problems = left?.length ?? 0;
  useEffect(() => {
    if (problems) list.current?.scrollIntoView({ block: "nearest" });
  }, [problems]);

  return (
    <Setting
      title="Check and repair"
      text="Looks for mods and other files that are damaged or gone, and downloads them again."
    >
      <div className="buttons">
        <button
          disabled={job !== null || !pack.files.length}
          title={waitingFor(job)}
          onClick={repair.start}
        >
          {job ? "Checking…" : "Check this pack"}
        </button>
        {!job && result && !problems && !repaired.length && (
          <Status
            kind="safe"
            text={result.checked === 1 ? "The file is fine" : `All ${result.checked} files are fine`}
          />
        )}
        {!job && repaired.length > 0 && (
          <Status kind="safe" text={`Repaired ${repaired.map((f) => f.title).join(", ")}`} />
        )}
      </div>
      {!job && problems > 0 && (
        <ul className="list repair-list" ref={list}>
          {left?.map(({ broken, file }) => (
            <li key={broken.path}>
              <Icon url={broken.icon_url} title={broken.title} />
              <div className="what">
                <strong>{broken.title}</strong>
                <span>
                  {broken.problem === "missing" ? "Its file is gone. " : "Its file is damaged. "}
                  {broken.why ??
                    "You added it yourself, so Packyard can't download it. Choose the file again, or remove it from the pack."}
                </span>
              </div>
              <div className="buttons">
                <button
                  aria-label={`Choose the file for ${broken.title}`}
                  onClick={() => void repair.replace(broken)}
                >
                  Choose file
                </button>
                <button
                  className="quiet"
                  aria-label={`Remove ${broken.title}`}
                  onClick={() => props.onRemove(file)}
                >
                  Remove
                </button>
              </div>
            </li>
          ))}
        </ul>
      )}
    </Setting>
  );
}
