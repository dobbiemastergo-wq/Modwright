import { type Arms, armNames } from "./api";

export function ArmChoice(props: { arms: Arms; onChange: (arms: Arms) => void }) {
  return (
    <div className="switch" role="group" aria-label="Arms">
      {(["classic", "slim"] as const).map((arms) => (
        <button
          key={arms}
          type="button"
          aria-pressed={props.arms === arms}
          onClick={() => props.onChange(arms)}
        >
          {armNames[arms]}
        </button>
      ))}
    </div>
  );
}
