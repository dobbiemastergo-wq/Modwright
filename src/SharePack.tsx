import { useEffect, useState } from "react";
import type { Pack } from "./api";
import "./share.css";
import { type ShareCode, sharePack } from "./shareApi";
import { Dialog, Progress } from "./ui";

export function SharePack({ pack, onClose }: { pack: Pack; onClose: () => void }) {
  const [shared, setShared] = useState<ShareCode | null>(null);
  const [copied, setCopied] = useState(false);
  const [error, setError] = useState("");

  useEffect(() => {
    let current = true;
    sharePack(pack.id).then(
      (result) => current && setShared(result),
      (e) => current && setError(String(e)),
    );
    return () => {
      current = false;
    };
  }, [pack.id]);

  async function copy(code: string) {
    try {
      await navigator.clipboard.writeText(code);
      setCopied(true);
      setError("");
    } catch {
      setError("Couldn't copy the code. Select it and press Ctrl+C.");
    }
  }

  return (
    <Dialog title={`Share ${pack.name}`} onClose={onClose}>
      {!shared && !error && <Progress label="Making the code" step={null} />}
      {shared && (
        <div className="share">
          <p>Send this code to a friend. They choose “Use a code” in Modwright and paste it.</p>
          <textarea
            aria-label="Code"
            readOnly
            rows={5}
            value={shared.code}
            onFocus={(e) => e.target.select()}
          />
          {shared.left_out.length > 0 && (
            <>
              <strong>Not in the code, because it isn't on Modrinth:</strong>
              <ul className="names">
                {shared.left_out.map((name, i) => (
                  <li key={i}>{name}</li>
                ))}
              </ul>
            </>
          )}
          {shared.off > 0 && (
            <p>What you switched off isn't in the code either, so your friend gets what you play.</p>
          )}
          <p>Settings and worlds aren't in the code. To share settings too, use Export.</p>
        </div>
      )}
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
      <div className="buttons">
        <button onClick={onClose}>Close</button>
        {shared && (
          <button className="primary" onClick={() => void copy(shared.code)}>
            {copied ? "Copied" : "Copy code"}
          </button>
        )}
      </div>
    </Dialog>
  );
}
