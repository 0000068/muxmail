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
  darkSurface: boolean,
  compact = false,
) {
  // A template's contents have no browsing context. Neutralize resource-bearing
  // attributes BEFORE handing DOMPurify anything a browser could speculatively load.
  const t = document.createElement("template");
  t.innerHTML = raw;
  const images = new Map<string, string>();
  let blocked = 0;
  let explicitColors = false;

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
    const rules = style
      .split(";")
      .map((v) => v.trim())
      .filter((v) =>
        /^(?:text-align|font-weight|font-style|color|background-color)\s*:\s*(?:#[\da-f]{3,8}|[a-z]{1,16}|[1-9]00)$/i.test(
          v,
        ),
      );
    if (rules.some((r) => /^(?:color|background-color)\s*:/i.test(r))) {
      explicitColors = true;
    }
    // In native dark reading mode, drop hardcoded text/background colors so simple
    // light-authored emails stay legible without harsh contrast inversion.
    const kept = darkSurface
      ? rules.filter((r) => !/^(?:color|background-color)\s*:/i.test(r))
      : rules;
    if (kept.length) el.setAttribute("style", kept.join(";"));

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
  const palette = darkSurface
    ? `background:#32363c;color:#eceff4;color-scheme:dark;`
    : `background:#ffffff;color:#1c1917;color-scheme:light;`;
  const linkColor = darkSurface ? "#94b6eb" : "#35588a";
  const quoteBorder = darkSurface ? "rgba(255,255,255,0.18)" : "rgba(0,0,0,0.14)";
  const quoteText = darkSurface ? "#a8b0bc" : "#5c6066";
  const hrColor = darkSurface ? "rgba(255,255,255,0.09)" : "rgba(0,0,0,0.08)";
  const codeBg = darkSurface ? "rgba(255,255,255,0.07)" : "rgba(0,0,0,0.05)";

  const bodyPad = compact ? "10px 14px 12px" : "22px 24px";
  const fontSize = compact ? "13.5px" : "14.5px";
  const css = `*{box-sizing:border-box}html,body{margin:0;overflow:hidden}body{padding:${bodyPad};${palette}font:${fontSize}/1.65 "Segoe UI Variable Text","Segoe UI","Microsoft YaHei UI",system-ui,sans-serif;overflow-wrap:anywhere;display:flow-root}p:first-child{margin-top:0}p:last-child{margin-bottom:0}img,table{max-width:100%}img{height:auto;border-radius:6px}table{width:auto!important;table-layout:fixed;border-collapse:collapse}pre{white-space:pre-wrap;padding:12px 14px;border-radius:8px;background:${codeBg};font:13px/1.55 "Cascadia Mono",Consolas,monospace}code{padding:1px 5px;border-radius:4px;background:${codeBg};font-family:"Cascadia Mono",Consolas,monospace;font-size:.9em}blockquote{margin:10px 0;padding:2px 0 2px 14px;border-left:3px solid ${quoteBorder};color:${quoteText}}hr{border:0;border-top:1px solid ${hrColor};margin:16px 0}a{color:${linkColor};text-decoration:none}a:hover{text-decoration:underline}`;
  return {
    blocked,
    explicitColors,
    srcdoc: `<!doctype html><html><head><meta charset="utf-8"><meta http-equiv="Content-Security-Policy" content="${csp}"><meta name="referrer" content="no-referrer"><style>${css}</style></head><body>${t.innerHTML}</body></html>`,
  };
}
