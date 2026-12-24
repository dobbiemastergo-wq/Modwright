import { useEffect, useState } from "react";
import type { Notice } from "../App";
import type { Pack } from "../api";
import { useJobs } from "../downloads/downloads";
import { changing } from "../downloads/queue";
import { Glyph } from "../icons";
import { prepareToPlay } from "../PlayButton";
import { Icon } from "../ui";
import { ago } from "./ago";
import { joinServer, listServers, type RecentServer, recentServers, type Server } from "./api";

interface Messages {
  onNotice: (notice: Notice) => void;
  onError: (error: unknown) => void;
}

/** Loads now, and again when the player comes back from the game. */
function useServers<T>(load: () => Promise<T[]>, onError: (error: unknown) => void, key: string) {
  const [servers, setServers] = useState<T[] | null>(null);
  useEffect(() => {
    let current = true;
    const refresh = () =>
      load().then(
        (all) => current && setServers(all),
        (error) => current && onError(error),
      );
    void refresh();
    window.addEventListener("focus", refresh);
    return () => {
      current = false;
      window.removeEventListener("focus", refresh);
    };
  }, [key]);
  return servers;
}

function ServerRow(props: { pack: Pack; server: Server; about: string } & Messages) {
  const { pack, server } = props;
  const jobs = useJobs();
  const change = changing(jobs, pack.id);
  const [mine, setMine] = useState(0);
  const busy = jobs.some((job) => job.id === mine);

  const join = () =>
    setMine(
      prepareToPlay(pack, {
        work: (onStep) => joinServer(pack.id, server, onStep),
        done: (name) =>
          props.onNotice({
            text: `The Minecraft Launcher is opening. Pick “${name}” next to its Play button, then press Play.`,
            stay: true,
          }),
      }),
    );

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
        onClick={join}
      >
        <Glyph name="play" />
        {busy ? "Getting ready…" : "Play"}
      </button>
    </li>
  );
}

/** The servers that were played on last, in any pack. */
export function JumpBackIn({ packs, ...messages }: { packs: Pack[] } & Messages) {
  const ids = packs.map((pack) => pack.id).join();
  const servers = useServers<RecentServer>(recentServers, messages.onError, ids);
  const rows = (servers ?? []).flatMap((server) => {
    const pack = packs.find((p) => p.id === server.pack_id);
    return pack ? [{ pack, server }] : [];
  });
  if (!rows.length) return null;
  return (
    <section aria-label="Jump back in">
      <div className="heading">
        <h2>Jump back in</h2>
      </div>
      <ul className="list">
        {rows.map(({ pack, server }) => (
          <ServerRow
            key={`${pack.id} ${server.address}`}
            pack={pack}
            server={server}
            about={`${pack.name} · ${ago(server.last_played ?? 0)}`}
            {...messages}
          />
        ))}
      </ul>
    </section>
  );
}

/** Every server in one pack. */
export function PackServers({ pack, ...messages }: { pack: Pack } & Messages) {
  const servers = useServers<Server>(() => listServers(pack.id), messages.onError, pack.id);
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
