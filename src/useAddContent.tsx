import { useState } from "react";
import type { Notice } from "./App";
import type { Pack, Step } from "./api";
import * as content from "./contentApi";
import { ShaderQuestion } from "./ShaderQuestion";

/** Where to switch something on in the game, which only the player can do. */
const inGame: Record<content.Kind, string | null> = {
  mod: null,
  resourcepack: "Switch it on in the game under Options, Resource Packs.",
  shader: "Switch it on in the game under Options, Video Settings, Shader Packs.",
};

interface Wanted {
  project_id: string;
  title: string;
  /** Without one, Modwright picks the best version. */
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

  async function start(wanted: Wanted) {
    if (kind !== "shader") return add(wanted, false);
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

  async function add(wanted: Wanted, withShaderMod: boolean) {
    const { project_id, title, version } = wanted;
    setAsking(null);
    setAdding({ id: project_id, step: null });
    try {
      const result = await content.addContent(
        id,
        kind,
        project_id,
        version ?? null,
        withShaderMod,
        (step) => setAdding((now) => now && { ...now, step }),
      );
      props.onChange(result.pack);
      const also = result.also_added.length ? `, with ${result.also_added.join(" and ")}` : "";
      const text = [`Added ${title}${also}.`, ...result.notes, inGame[kind]];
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
