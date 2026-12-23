import "./modPage.css";

/** The title in a row of a list, which opens the page about it. */
export function OpenPage({ title, onOpen }: { title: string; onOpen: () => void }) {
  return (
    <button className="open-page" aria-label={`About ${title}`} onClick={onOpen}>
      {title}
    </button>
  );
}
