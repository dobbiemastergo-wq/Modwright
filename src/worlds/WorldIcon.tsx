import { worldIcon } from "../history/api";
import { Picture } from "../history/Picture";
import "./worlds.css";

/** The picture that the game made of a world, or its first letter. */
export function WorldIcon(props: {
  pack: string;
  folder: string;
  name: string;
  lastPlayed: number | null;
  /** Only backups of it are left. */
  gone?: boolean;
}) {
  const { pack, folder } = props;
  const letter = [...props.name][0]?.toUpperCase();
  return (
    <div className="icon blank world-icon">
      {props.gone ? (
        letter
      ) : (
        <Picture
          load={() => worldIcon(pack, folder)}
          of={`${folder} ${props.lastPlayed}`}
          label=""
        >
          {letter}
        </Picture>
      )}
    </div>
  );
}
