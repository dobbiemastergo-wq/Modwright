import { useState } from "react";
import type { Notice } from "./App";
import type { Pack, Step } from "./api";
import * as content from "./contentApi";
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
  const [adding, setAdding] = useState<{ id: string; step: Step | null } | null>(null);
  const [asking, setAsking] = useState<{
    wanted: Wanted;
    shaderMod: content.ShaderMod;
  } | null>(null);

  /** On trial, the player is asked to keep or undo it after playing. Only for mods. */
  async function start(wanted: Wanted, onTrial = false) {
    if (kind !== "shader") return add(wanted, false, onTrial);
    setAdding({ id: wanted.project_id, step: null });
    try {
      const shaderMod = await content.shaderMod(id);
      if (shaderMod.state === "ready") return await add(wanted, false);
      setAsking({ wanted, shaderMod });
    } catch (error) {
      onError(error);
    } finally {
      setAdding(null);
    }
  }

  async function add(wanted: Wanted, withShaderMod: boolean, onTrial = false) {
    const { project_id, title, version } = wanted;
    setAsking(null);
    setAdding({ id: project_id, step: null });
    try {
      const onStep = (step: Step) => setAdding((now) => now && { ...now, step });
      const result = onTrial
        ? await tryMod(id, project_id, onStep)
        : await content.addContent(id, kind, project_id, version ?? null, withShaderMod, onStep);
      props.onChange(result.pack);
      const also = result.also_added.length ? `, with ${result.also_added.join(" and ")}` : "";
      const text = [`Added ${title}${also}.`, ...result.notes, inGame[kind]];
      if (onTrial) text.push("Play the pack, then choose if you keep it.");
      props.onNotice({ text: text.filter(Boolean).join(" ") });
    } catch (error) {
      onError(error);
    } finally {
      setAdding(null);
    }
  }

  const question = asking && (
    <ShaderQuestion
      pack={pack}
      shader={asking.wanted.title}
      shaderMod={asking.shaderMod}
      onAdd={(withShaderMod) => void add(asking.wanted, withShaderMod)}
      onClose={() => setAsking(null)}
    />
  );
  return { adding, start, question };
}
