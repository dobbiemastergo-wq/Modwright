import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useState } from "react";
import { Dialog } from "../ui";
import { downloads, useJobs } from "./downloads";
import { stopsWhenClosed } from "./queue";

/** Asks before Packyard closes while it is still busy. */
export function CloseQuestion() {
  const [asking, setAsking] = useState(false);
  const busy = useJobs().filter(stopsWhenClosed);

  useEffect(() => {
    const listening = getCurrentWindow().onCloseRequested((event) => {
      if (!downloads.jobs.some(stopsWhenClosed)) return;
      event.preventDefault();
      setAsking(true);
    });
    return () => void listening.then((stop) => stop());
  }, []);

  if (!asking) return null;
  const close = () => void getCurrentWindow().destroy();
  return (
    <Dialog title="Close Packyard?" onClose={() => setAsking(false)}>
      {busy.length > 0 ? (
        <>
          <p>This isn't finished yet, and stops if you close now:</p>
          <ul className="plain">
            {busy.map((job) => (
              <li key={job.id}>{job.task.label}</li>
            ))}
          </ul>
        </>
      ) : (
        <p>Everything is finished now.</p>
      )}
      <div className="buttons">
        <button onClick={() => setAsking(false)}>Keep open</button>
        <button className={busy.length > 0 ? "danger" : "primary"} onClick={close}>
          {busy.length > 0 ? "Close anyway" : "Close"}
        </button>
      </div>
    </Dialog>
  );
}
