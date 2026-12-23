import DOMPurify from "dompurify";
import { marked } from "marked";

/** Texts from Modrinth can be written by anyone, so only what is listed here gets through. */
const tags = [
  ..."h1 h2 h3 h4 h5 h6 p br hr div span center blockquote pre code kbd samp".split(" "),
  ..."b strong i em u s del ins mark small sub sup a img".split(" "),
  ..."ul ol li dl dt dd table thead tbody tfoot tr th td caption".split(" "),
  ..."details summary figure figcaption".split(" "),
];
const attributes = "href src alt title width height align start colspan rowspan open".split(" ");

/** The only site that the security policy of the app loads pictures from. */
const pictureHost = "cdn.modrinth.com";

/** The address of a website, or nothing for anything else. */
export function webLink(address: string | null) {
  if (!address || address.startsWith("#")) return null;
  try {
    const url = new URL(address, "https://modrinth.com/");
    return url.protocol === "https:" || url.protocol === "http:" ? url.href : null;
  } catch {
    return null;
  }
}

/** Whether the app may load this picture. */
export function isPicture(address: string | null) {
  const link = webLink(address);
  return link !== null && link.startsWith(`https://${pictureHost}/`);
}

/** Turns videos, which can't be played here, into links to them. */
function linkVideos(page: Document) {
  for (const frame of page.querySelectorAll("iframe")) {
    const link = webLink(frame.getAttribute("src"));
    const id = link?.match(/^https:\/\/www\.youtube(?:-nocookie)?\.com\/embed\/([\w-]+)/)?.[1];
    if (!id) continue;
    const a = page.createElement("a");
    a.setAttribute("href", `https://www.youtube.com/watch?v=${id}`);
    a.textContent = "Watch the video";
    frame.replaceWith(a);
  }
}

/** The address moves to `data-link`, so that a click can never leave the app's own page. */
function disarm(a: Element) {
  const link = webLink(a.getAttribute("href"));
  a.removeAttribute("href");
  if (!link) return;
  a.setAttribute("data-link", link);
  a.setAttribute("title", link);
  a.setAttribute("role", "link");
  a.setAttribute("tabindex", "0");
}

function replacePicture(img: Element) {
  const page = img.ownerDocument;
  const link = webLink(img.getAttribute("src"));
  const text = img.getAttribute("alt")?.trim();
  if (img.closest("a") || !link) {
    img.replaceWith(text ?? "");
    return;
  }
  const a = page.createElement("a");
  a.setAttribute("href", link);
  a.textContent = text || "Show picture";
  img.replaceWith(a);
}

/** Makes Markdown, with any HTML in it, into something that can only be read. */
export function safeHtml(markdown: string): DocumentFragment {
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
  for (const img of safe.querySelectorAll("img")) {
    if (isPicture(img.getAttribute("src"))) img.setAttribute("loading", "lazy");
    else replacePicture(img);
  }
  for (const a of safe.querySelectorAll("a")) disarm(a);
  return safe;
}
