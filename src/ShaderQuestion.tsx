import { loaderNames, type Pack } from "./api";
import type { ShaderMod } from "./contentApi";
import { Dialog } from "./ui";

/** Asked before adding a shader to a pack in which shaders don't work yet. */
export function ShaderQuestion(props: {
  pack: Pack;
  /** Title of the shader. */
  shader: string;
  shaderMod: ShaderMod;
  onAdd: (withShaderMod: boolean) => void;
  onClose: () => void;
}) {
  const { pack, shader, shaderMod, onAdd, onClose } = props;
  if (shaderMod.state === "missing" || shaderMod.state === "off") {
    const { title } = shaderMod;
    const missing = shaderMod.state === "missing";
    return (
      <Dialog title={missing ? `Add ${title} too?` : `Switch ${title} on?`} onClose={onClose}>
        <p>
          {shader} only works with a mod such as {title}, which{" "}
          {missing ? "isn't in this pack yet" : "is switched off in this pack"}.
        </p>
        <div className="buttons">
          <button onClick={() => onAdd(false)}>Only the shader</button>
          <button className="primary" onClick={() => onAdd(true)}>
            {missing ? "Add both" : "Switch on and add"}
          </button>
        </div>
      </Dialog>
    );
  }
  return (
    <Dialog title="Shaders won't work in this pack" onClose={onClose}>
      <p>
        They need a mod such as Iris, and Modrinth has none for {loaderNames[pack.loader]}{" "}
        {pack.minecraft}.
      </p>
      <div className="buttons">
        <button onClick={onClose}>Cancel</button>
        <button onClick={() => onAdd(false)}>Add anyway</button>
      </div>
    </Dialog>
  );
}
