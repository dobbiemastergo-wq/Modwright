import { type SyntheticEvent, useLayoutEffect, useRef } from "react";
import { anchorOf } from "./links";
import { throughService } from "./pictures";
import { safeHtml } from "./safeHtml";

/** Asks the image service for a picture that doesn't load, and else leaves a link to it. */
function mend(event: Event) {
  const img = event.target;
  if (!(img instanceof HTMLImageElement)) return;
  const source = img.dataset.source ?? "";
  const other = throughService(source);
  if (img.src !== other) {
    img.src = other;
    return;
  }
  const text = document.createElement(img.closest("a") ? "span" : "a");
  text.textContent = img.alt || "Picture that can't be shown here";
  text.dataset.broken = source;
  if (text instanceof HTMLAnchorElement) {
    text.dataset.link = source;
    text.role = "link";
    text.tabIndex = 0;
  }
  img.replaceWith(text);
}

/** Shows a text from Modrinth. Its links are given to `onLink`, and never open in the app. */
export function RichText(props: {
  text: string;
  /** Where the source code is, for links to files in it. */
  source?: string | null;
  onLink: (link: string) => void;
}) {
  const { text, source } = props;
  const ref = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const box = ref.current!;
    // Problems with pictures don't bubble, so they have to be caught on the way down.
    box.addEventListener("error", mend, true);
    box.replaceChildren(safeHtml(text, source));
    return () => box.removeEventListener("error", mend, true);
  }, [text, source]);

  function open(event: SyntheticEvent) {
    const clicked = (event.target as Element).closest<HTMLElement>("a[data-link], a[data-anchor]");
    if (!clicked) return;
    const { link, anchor } = clicked.dataset;
    if (link) return props.onLink(link);
    const headings = ref.current!.querySelectorAll("h1, h2, h3, h4, h5, h6");
    const heading = [...headings].find((h) => anchorOf(h.textContent) === anchor?.toLowerCase());
    heading?.scrollIntoView();
  }
  return (
    <div
      ref={ref}
      className="rich-text"
      onClick={open}
      onKeyDown={(event) => event.key === "Enter" && open(event)}
    />
  );
}
