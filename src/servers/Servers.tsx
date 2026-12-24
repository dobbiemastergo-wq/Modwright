import { useCallback } from "react";
import type { Notice } from "../App";
import type { Pack } from "../api";
import { useFresh } from "../history/HistoryPage";
import { Glyph } from "../icons";
import { useStraightTo } from "../PlayButton";
import { Icon } from "../ui";
import { ago } from "./ago";
import { joinServer, listServers, type Server } from "./api";

export interface Messages {
  onNotice: (notice: Notice) => void;
  onError: (error: unknown) => void;
}

export function ServerRow(props: { pack: Pack; server: Server; about: string } & Messages) {
  const { pack, server } = props;
  const { busy, change, start, question } = useStraightTo(pack, props);

  return (
    <li>
      <Icon url={server.icon && `data:image/png;base64,${server.icon}`} title={server.name} />
      <div className="what">
        <strong>{server.name}</strong>
        <span>{props.about}</span>
      </div>
      <button
        aria-label={`Play on ${server.name}`}
        disabled={busy || change !== undefined}
        title={change?.task.label}
        onClick={() => start((onStep) => joinServer(pack.id, server, onStep))}
      >
        <Glyph name="play" />
        {busy ? "Getting ready…" : "Play"}
      </button>
      {question}
    </li>
  );
}

/** Every server in one pack. */
export function PackServers({ pack, ...messages }: { pack: Pack } & Messages) {
  const load = useCallback(() => listServers(pack.id), [pack.id]);
  const [servers] = useFresh(load, messages.onError);
  if (!servers) return null;
  if (!servers.length) {
    return (
      <div className="empty">
        <h2>No servers yet</h2>
        <p>Join a server in Minecraft with this pack. Next time you can go straight to it from here.</p>
      </div>
    );
  }
  return (
    <ul className="list">
      {servers.map((server) => {
        const played = server.last_played === null ? "not played recently" : ago(server.last_played);
        const address = server.name === server.address ? "" : `${server.address} · `;
        return (
          <ServerRow
            key={server.address}
            pack={pack}
            server={server}
            about={`${address}${played}`}
            {...messages}
          />
        );
      })}
    </ul>
  );
}
