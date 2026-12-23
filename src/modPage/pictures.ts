/**
 * Where pictures may come from. Modrinth's website works the same way: a few sites are
 * used directly, and everything else goes through an image service, so an author can't
 * see who reads the page. The security policy in `tauri.conf.json` has the same list.
 */
export const pictureHosts = [
  "cdn.modrinth.com",
  "i.imgur.com",
  "raw.githubusercontent.com",
  "user-images.githubusercontent.com",
  "avatars.githubusercontent.com",
  "img.shields.io",
  "i.postimg.cc",
];
export const service = "wsrv.nl";

/** The address of a website, or nothing for anything else. */
export function webLink(address: string | null | undefined) {
  if (!address || address.startsWith("#")) return null;
  try {
    const url = new URL(address, "https://modrinth.com/");
    return url.protocol === "https:" || url.protocol === "http:" ? url.href : null;
  } catch {
    return null;
  }
}

/** The address to ask the image service for. `n=-1` keeps animations moving. */
export const throughService = (link: string) =>
  `https://${service}/?url=${encodeURIComponent(link)}&n=-1`;

/** The address to show a picture from, or nothing if it isn't on a website. */
export function pictureAddress(address: string | null | undefined) {
  const link = webLink(address);
  if (!link) return null;
  const { protocol, host, username } = new URL(link);
  const direct = protocol === "https:" && !username && [...pictureHosts, service].includes(host);
  return direct ? link : throughService(link);
}
