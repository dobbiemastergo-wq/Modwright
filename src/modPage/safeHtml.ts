import DOMPurify from "dompurify";
import { marked } from "marked";
import { linkAddress } from "./links";
import { pictureAddress, webLink } from "./pictures";

/** Texts from Modrinth can be written by anyone, so only what is listed here gets through. */
const tags = [
  ..."h1 h2 h3 h4 h5 h6 p br hr div span center blockquote pre code kbd samp".split(" "),
  ..."b strong i em u s del ins mark small sub sup a img".split(" "),
  ..."ul ol li dl dt dd table thead tbody tfoot tr th td caption".split(" "),
  ..."details summary figure figcaption".split(" "),
];
const attributes = "href src alt title width height align start colspan rowspan open".split(" ");

/** Turns videos, which can't be played here, into their picture with a link. */
function linkVideos(page: Document) {
  for (const frame of page.querySelectorAll("iframe")) {
    const link = webLink(frame.getAttribute("src"));
    const id = link?.match(/^https:\/\/www\.youtube(?:-nocookie)?\.com\/embed\/([\w-]+)/)?.[1];
    if (!id) continue;
    const a = page.createElement("a");
    a.setAttribute("href", `https://www.youtube.com/watch?v=${id}`);
    const img = page.createElement("img");
    img.setAttribute("src", `https://i.ytimg.com/vi/${id}/hqdefault.jpg`);
    img.setAttribute("alt", "Watch the video");
    a.append(img);
    frame.replaceWith(a);
  }
}

/** The address moves to `data-link`, so that a click can never leave the app's own page. */
function disarm(a: Element, source: string | null | undefined) {
  const address = a.getAttribute("href");
  const link = linkAddress(address, source);
  a.removeAttribute("href");
  if (link) {
    a.setAttribute("data-link", link);
    a.setAttribute("title", link);
  } else if (address?.startsWith("#") && address.length > 1) {
    a.setAttribute("data-anchor", address.slice(1));
  } else {
    return;
  }
  a.setAttribute("role", "link");
  a.setAttribute("tabindex", "0");
}

/** Shows a picture from where that is allowed, and remembers where it came from. */
function placePicture(img: Element) {
  const source = webLink(img.getAttribute("src"));
  const address = pictureAddress(source);
  if (!source || !address) {
    img.replaceWith(img.getAttribute("alt") ?? "");
    return;
  }
  // Some pages have dozens of large ones, and most are never scrolled to.
  img.setAttribute("loading", "lazy");
  img.setAttribute("src", address);
  img.setAttribute("data-source", source);
}

/**
 * Makes Markdown, with any HTML in it, into something that can only be read. `source` is
 * the address of the mod's source code.
 */
export function safeHtml(markdown: string, source?: string | null): DocumentFragment {
  const html = marked.parse(markdown, { async: false, gfm: true });
  // Nothing in a document that was made this way runs or loads.
  const page = new DOMParser().parseFromString(html, "text/html");
  linkVideos(page);
  const safe = DOMPurify.sanitize(page.body.innerHTML, {
    ALLOWED_TAGS: tags,
    ALLOWED_ATTR: attributes,
    ALLOW_ARIA_ATTR: false,
    ALLOW_DATA_ATTR: false,
    RETURN_DOM_FRAGMENT: true,
  });
  if (!safe) return document.createDocumentFragment();
  for (const img of safe.querySelectorAll("img")) placePicture(img);
  for (const a of safe.querySelectorAll("a")) disarm(a, source);
  for (const img of safe.querySelectorAll('img[data-source^="https://i.ytimg.com/vi/"]')) {
    img.closest("a")?.classList.add("video");
  }
  return safe;
}
