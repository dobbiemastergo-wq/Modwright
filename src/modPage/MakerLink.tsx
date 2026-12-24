import type { SearchHit } from "../api";
import type { MakerRef } from "./api";

/** The name of who made something, which opens their page. */
export function MakerLink({ maker, onOpen }: { maker: MakerRef; onOpen: (maker: MakerRef) => void }) {
  return (
    <button className="maker-link" title={`Everything by ${maker.name}`} onClick={() => onOpen(maker)}>
      {maker.name}
    </button>
  );
}

const count = new Intl.NumberFormat("en", { notation: "compact", maximumFractionDigits: 1 });

/** The last line of a search result. */
export function HitFacts(props: { hit: SearchHit; onMaker: (maker: MakerRef) => void }) {
  const { hit } = props;
  const maker = makerOfHit(hit);
  return (
    <>
      {maker ? <MakerLink maker={maker} onOpen={props.onMaker} /> : hit.author}
      {` · ${count.format(hit.downloads)} downloads`}
    </>
  );
}

/** Who a search result is from: a group, or else its author. */
function makerOfHit(hit: SearchHit): MakerRef | null {
  if (hit.organization && hit.organization_id) {
    return { kind: "organization", id: hit.organization_id, name: hit.organization, icon_url: null };
  }
  return hit.author_id
    ? { kind: "user", id: hit.author_id, name: hit.author, icon_url: null }
    : null;
}
