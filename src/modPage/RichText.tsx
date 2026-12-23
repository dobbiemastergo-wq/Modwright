import { type SyntheticEvent, useLayoutEffect, useRef } from "react";
import { openLink } from "./api";
import { safeHtml } from "./safeHtml";

/** Shows a text from Modrinth. Its links open in the browser, never in the app. */
export function RichText({ text, onError }: { text: string; onError: (error: unknown) => void }) {
  const ref = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    ref.current?.replaceChildren(safeHtml(text));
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
