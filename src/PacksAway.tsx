import { useEffect } from "react";
import { Landscape } from "./covers/Landscape";
import { looks } from "./covers/looks";

/** Takes the place of the library while the drive with the packs isn't connected. */
export function PacksAway(props: {
  folder: string;
  onRetry: () => void;
  onSettings: () => void;
}) {
  const { onRetry } = props;
  // The player comes back to this window after connecting it.
  useEffect(() => {
    window.addEventListener("focus", onRetry);
    return () => window.removeEventListener("focus", onRetry);
  }, [onRetry]);
  return (
    <section className="feature">
      <Landscape look={looks[0]} seed="first pack" />
      <div className="feature-body">
        <div>
          <h1>Your packs aren't here now</h1>
          <p>They are in {props.folder}. Connect that drive to see them again.</p>
        </div>
        <div className="buttons">
          <button onClick={props.onSettings}>Choose another folder</button>
          <button className="primary" onClick={onRetry}>
            Try again
          </button>
        </div>
      </div>
    </section>
  );
}
