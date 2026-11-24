import DOMPurify from "dompurify";
import { safeLink } from "./mail-format";

const tags =
  "a abbr b blockquote br caption center code col colgroup dd del div dl dt em h1 h2 h3 h4 h5 h6 hr i img li ol p pre s small span strong sub sup table tbody td th thead tr u ul".split(
    " ",
  );
const forbidden = [
  "script",
  "iframe",
  "object",
  "embed",
  "form",
  "base",
  "meta",
  "link",
  "style",
  "template",
];
const raster =
  /^data:image\/(?:png|jpeg|gif|webp|avif);base64,[a-z0-9+/=\s]+$/i;

export function mailDocument(
  raw: string,
  origin: string,
  allowImages: boolean,
) {
  // A template's contents have no browsing context. Neutralize resource-bearing
  // attributes BEFORE handing DOMPurify anything a browser could speculatively load.
  const t = document.createElement("template");
  t.innerHTML = raw;
  const images = new Map<string, string>();
  let blocked = 0;
  for (const el of t.content.querySelectorAll("*")) {
    if (
      el.namespaceURI !== "http://www.w3.org/1999/xhtml" ||
      !tags.includes(el.localName)
    ) {
      el.remove();
      continue;
    }
    const href = el.getAttribute("href") || "",
      src = el.getAttribute("src") || "",
      alt = el.getAttribute("alt") || "";
    const span = el.getAttribute("colspan"),
      style = el.getAttribute("style") || "";
    for (const attr of [...el.attributes]) el.removeAttributeNode(attr);
    // Preserve basic typographic styling, never URL-bearing CSS or positioned overlays.
    const typography = style
      .split(";")
      .map((v) => v.trim())
      .filter((v) =>
        /^(?:text-align|font-weight|font-style|color|background-color)\s*:\s*(?:#[\da-f]{3,8}|[a-z]{1,16}|[1-9]00)$/i.test(
          v,
        ),
      )
      .join(";");
    if (typography) el.setAttribute("style", typography);
    if (span && /^\d{1,2}$/.test(span) && ["td", "th"].includes(el.localName))
      el.setAttribute("colspan", span);
    if (el.localName === "a" && safeLink(href)) {
      el.setAttribute("href", "#");
      el.setAttribute("data-link", safeLink(href));
    }
    if (el.localName !== "img") continue;
    el.setAttribute("alt", alt || "邮件图片");
    let img = "";
    if (raster.test(src)) img = src;
    else if (src && !src.startsWith("data:")) {
      let resolved = "";
      try {
        resolved = safeLink(new URL(src, origin).href, true);
      } catch {
        /* unresolvable */
      }
      if (allowImages && resolved) img = resolved;
      else {
        blocked++;
        el.replaceWith(
          t.content.ownerDocument.createTextNode(`[${alt || "外部图片"}]`),
        );
      }
    }
    if (img) {
      const k = String(images.size);
      images.set(k, img);
      el.setAttribute("data-img", k);
    }
  }
  t.innerHTML = DOMPurify.sanitize(t.innerHTML, {
    ALLOWED_TAGS: tags,
    ALLOWED_ATTR: ["style", "colspan", "href", "alt", "data-link", "data-img"],
    ALLOW_DATA_ATTR: false,
    FORBID_TAGS: forbidden,
    FORBID_ATTR: ["onerror", "onload", "onclick", "onmouseover", "srcdoc"],
  });
  for (const el of t.content.querySelectorAll("img[data-img]")) {
    const src = images.get(el.getAttribute("data-img")!);
    if (src) el.setAttribute("src", src);
    el.removeAttribute("data-img");
  }
  const csp = `default-src 'none'; script-src 'none'; style-src 'unsafe-inline'; img-src data:${allowImages ? " https:" : ""}; font-src data:; base-uri 'none'; form-action 'none'`;
  const css = `*{box-sizing:border-box}html,body{margin:0;overflow:hidden}body{padding:20px;background:#fff;color:#1e1715;font:15px/1.65 "Segoe UI",sans-serif;overflow-wrap:anywhere;display:flow-root}img,table{max-width:100%}img{height:auto}table{width:auto!important;table-layout:fixed;border-collapse:collapse}pre{white-space:pre-wrap}blockquote{margin-left:0;padding-left:12px;border-left:3px solid #ddd}a{color:#0470e6}`;
  return {
    blocked,
    srcdoc: `<!doctype html><html><head><meta charset="utf-8"><meta http-equiv="Content-Security-Policy" content="${csp}"><meta name="referrer" content="no-referrer"><style>${css}</style></head><body>${t.innerHTML}</body></html>`,
  };
}
