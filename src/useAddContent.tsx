import { useState } from "react";
import type { Notice } from "./App";
import type { Pack } from "./api";
import * as content from "./contentApi";
import { downloads, useJobs } from "./downloads/downloads";
import { isActive } from "./downloads/queue";
import { ShaderQuestion } from "./ShaderQuestion";
import { tryMod } from "./trying/api";

/** Where to switch something on in the game, which only the player can do. */
const inGame: Record<content.Kind, string | null> = {
  mod: null,
  resourcepack: "Switch it on in the game under Options, Resource Packs.",
  shader: "Switch it on in the game under Options, Video Settings, Shader Packs.",
};

interface Wanted {
  project_id: string;
  title: string;
  icon_url: string | null;
  /** Without one, Packyard picks the best version. */
  version?: string;
}

/** Adds something from Modrinth to a pack, and first asks about the mod that shaders need. */
export function useAddContent(props: {
  pack: Pack;
  kind: content.Kind;
  onChange: (pack: Pack) => void;
  onNotice: (notice: Notice) => void;
  onError: (error: unknown) => void;
}) {
  const { pack, kind, onError } = props;
  const { id } = pack;
  const jobs = useJobs();
  /** What Packyard looks up for a shader, before it can ask or add anything. */
  const [checking, setChecking] = useState<string | null>(null);
  const [asking, setAsking] = useState<{
    wanted: Wanted;
    shaderMod: content.ShaderMod;
  } | null>(null);

  /** On trial, the player is asked to keep or undo it after playing. Only for mods. */
  async function start(wanted: Wanted, onTrial = false) {
    if (kind !== "shader") return add(wanted, false, onTrial);
    setChecking(wanted.project_id);
    try {
      const shaderMod = await content.shaderMod(id);
      if (shaderMod.state === "ready") add(wanted, false);
      else setAsking({ wanted, shaderMod });
    } catch (error) {
      onError(error);
    } finally {
      setChecking(null);
    }
  }

  function add(wanted: Wanted, withShaderMod: boolean, onTrial = false) {
    const { project_id, title, version, icon_url } = wanted;
    setAsking(null);
    downloads.run({
      label: `${onTrial ? "Trying" : "Adding"} ${title}`,
      pack,
      icon: icon_url,
      key: `add ${project_id}`,
      work: (onStep) =>
        onTrial
          ? tryMod(id, project_id, onStep)
          : content.addContent(id, kind, project_id, version ?? null, withShaderMod, onStep),
      done: (result) => {
        props.onChange(result.pack);
        const also = result.also_added.length ? `, with ${result.also_added.join(" and ")}` : "";
        const text = [`Added ${title}${also}.`, ...result.notes, inGame[kind]];
        if (onTrial) text.push("Play the pack, then choose if you keep it.");
        props.onNotice({ text: text.filter(Boolean).join(" ") });
      },
    });
  }

  /** Whether a project is being added, and the job that does it once there is one. */
  function adding(project: string) {
    const is = (job: (typeof jobs)[number]) =>
      isActive(job) && job.task.pack?.id === id && job.task.key === `add ${project}`;
    const job = jobs.find(is);
    return { busy: job !== undefined || checking === project, job };
  }

  const question = asking && (
    <ShaderQuestion
      pack={pack}
      shader={asking.wanted.title}
      shaderMod={asking.shaderMod}
      onAdd={(withShaderMod) => add(asking.wanted, withShaderMod)}
      onClose={() => setAsking(null)}
    />
  );
  return { adding, start, question };
}
