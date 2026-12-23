import { type SyntheticEvent, useLayoutEffect, useRef } from "react";
import { openLink } from "./api";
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

/** Shows a text from Modrinth. Its links open in the browser, never in the app. */
export function RichText({ text, onError }: { text: string; onError: (error: unknown) => void }) {
  const ref = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const box = ref.current!;
    // Problems with pictures don't bubble, so they have to be caught on the way down.
    box.addEventListener("error", mend, true);
    box.replaceChildren(safeHtml(text));
    return () => box.removeEventListener("error", mend, true);
  }, [text]);

  function open(event: SyntheticEvent) {
    const link = (event.target as Element).closest<HTMLElement>("a[data-link]")?.dataset.link;
    if (link) void openLink(link).catch(onError);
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
