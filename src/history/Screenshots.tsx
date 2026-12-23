import { useCallback, useState } from "react";
import { Dialog } from "../ui";
import * as api from "./api";
import { type SectionProps, useFresh } from "./HistoryPage";
import { Picture } from "./Picture";
import { when } from "./words";

const AT_FIRST = 8;

export function Screenshots({ pack, onNotice, onError }: SectionProps) {
  const load = useCallback(() => api.listScreenshots(pack.id), [pack.id]);
  const [shots, refresh] = useFresh(load, onError);
  const [all, setAll] = useState(false);
  const [open, setOpen] = useState<api.Screenshot | null>(null);
  const [deleting, setDeleting] = useState(false);
  if (!shots) return null;

  const at = shots.findIndex((s) => s.name === open?.name);
  const close = () => {
    setOpen(null);
    setDeleting(false);
  };

  async function copy(shot: api.Screenshot) {
    try {
      const png = new Blob([await api.readScreenshot(pack.id, shot.name)], { type: "image/png" });
      await navigator.clipboard.write([new ClipboardItem({ "image/png": png })]);
      onNotice({ text: "The screenshot was copied" });
    } catch (error) {
      onError(`Couldn't copy the screenshot. ${error}`);
    }
    close();
  }

  async function remove(shot: api.Screenshot) {
    close();
    try {
      await api.deleteScreenshot(pack.id, shot.name);
      onNotice({ text: "The screenshot was moved to the Recycle Bin" });
    } catch (error) {
      onError(error);
    }
    void refresh();
  }

  return (
    <section className="history-section">
      <h2>Screenshots</h2>
      {shots.length === 0 && <p className="none">Press F2 in the game to take one.</p>}
      <div className="shots">
        {(all ? shots : shots.slice(0, AT_FIRST)).map((shot) => (
          <button
            key={shot.name}
            aria-label={`Screenshot of ${when(shot.taken)}`}
            onClick={() => setOpen(shot)}
          >
            <Picture
              load={() => api.readScreenshot(pack.id, shot.name)}
              of={shot.name}
              label=""
              width={480}
            >
              Can't be shown
            </Picture>
          </button>
        ))}
      </div>
      {!all && shots.length > AT_FIRST && (
        <button className="more" onClick={() => setAll(true)}>
          Show all {shots.length}
        </button>
      )}
      {open && at >= 0 && (
        <div className="wide-dialog">
          <Dialog title={when(open.taken)} onClose={close}>
            <Picture
              load={() => api.readScreenshot(pack.id, open.name)}
              of={open.name}
              label={`Screenshot of ${when(open.taken)}`}
            >
              <p>This screenshot can't be shown.</p>
            </Picture>
            {deleting ? (
              <div className="buttons">
                <p>Move this screenshot to the Recycle Bin?</p>
                <button onClick={() => setDeleting(false)}>Cancel</button>
                <button className="danger" onClick={() => void remove(open)}>
                  Delete screenshot
                </button>
              </div>
            ) : (
              <div className="buttons">
                <button disabled={at === 0} onClick={() => setOpen(shots[at - 1])}>
                  Newer
                </button>
                <button disabled={at === shots.length - 1} onClick={() => setOpen(shots[at + 1])}>
                  Older
                </button>
                <span className="gap" />
                <button className="quiet" onClick={() => setDeleting(true)}>
                  Delete
                </button>
                <button onClick={() => void api.showScreenshot(pack.id, open.name).catch(onError)}>
                  Show file
                </button>
                {open.name.endsWith(".png") && (
                  <button onClick={() => void copy(open)}>Copy</button>
                )}
                <button className="primary" onClick={close}>
                  Close
                </button>
              </div>
            )}
          </Dialog>
        </div>
      )}
    </section>
  );
}
