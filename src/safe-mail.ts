import DOMPurify from "dompurify";
import { safeLink } from "./mail-format";

const tags =
  "a abbr address article aside b blockquote br caption center code col colgroup dd del details div dl dt em figcaption figure footer h1 h2 h3 h4 h5 h6 header hr i img li main mark nav ol p pre s section small span strong sub summary sup table tbody td th thead time tr u ul".split(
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
  "svg",
  "math",
  "noscript",
  "head",
  "title",
];
const forbiddenSet = new Set(forbidden);
const tagSet = new Set(tags);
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

  // Walk elements bottom-up so unwrapping unknown structural containers keeps
  // legitimate receipt/body text intact while forbidden tags are dropped wholesale.
  // Use `t.content.contains(el)` (NOT `el.isConnected`, which is always false inside an offline <template>).
  const all = [...t.content.querySelectorAll("*")].reverse();
  for (const el of all) {
    if (!t.content.contains(el)) continue;
    const local = el.localName.toLowerCase();
    if (
      el.namespaceURI !== "http://www.w3.org/1999/xhtml" ||
      forbiddenSet.has(local)
    ) {
      el.remove();
      continue;
    }
    if (!tagSet.has(local)) {
      el.replaceWith(...el.childNodes);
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

    if (span && /^\d{1,2}$/.test(span) && ["td", "th"].includes(local))
      el.setAttribute("colspan", span);
    if (local === "a" && safeLink(href)) {
      el.setAttribute("href", "#");
      el.setAttribute("data-link", safeLink(href));
    }
    if (local !== "img") continue;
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

  // Only count rendered text or images that actually have a valid `src` so empty <img> tags
  // never suppress a legitimate plain-text fallback.
  const hasVisibleContent =
    Boolean((t.content.textContent || "").trim()) ||
    t.content.querySelector("img[src]") !== null;

  const csp = `default-src 'none'; script-src 'none'; style-src 'unsafe-inline'; img-src data:${allowImages ? " https:" : ""}; font-src data:; base-uri 'none'; form-action 'none'`;
  const palette = darkSurface
    ? `background:${compact ? "#232326" : "#1c1c1e"};color:#f2f2f7;color-scheme:dark;`
    : `background:#ffffff;color:#1d1d1f;color-scheme:light;`;
  const linkColor = darkSurface ? "#4da6ff" : "#0066cc";
  const quoteBorder = darkSurface ? "rgba(255,255,255,0.2)" : "rgba(0,0,0,0.16)";
  const quoteText = darkSurface ? "#aeaeb2" : "#515155";
  const hrColor = darkSurface ? "rgba(255,255,255,0.09)" : "rgba(0,0,0,0.08)";
  const codeBg = darkSurface ? "rgba(255,255,255,0.08)" : "rgba(0,0,0,0.05)";

  const bodyPad = compact ? "2px 0 4px" : "0";
  const bodyType = compact ? "13.5px/22px" : "14px/23.5px";
  const css = `*{box-sizing:border-box}html,body{margin:0;overflow:hidden}body{padding:${bodyPad};${palette}font:${bodyType} -apple-system,BlinkMacSystemFont,"SF Pro Text","Segoe UI Variable Text","Segoe UI","PingFang SC","Microsoft YaHei UI","Microsoft YaHei",system-ui,sans-serif;-webkit-font-smoothing:antialiased;overflow-wrap:anywhere;display:flow-root}p:first-child{margin-top:0}p:last-child{margin-bottom:0}img,table{max-width:100%}img{height:auto;border-radius:6px}table{width:auto!important;table-layout:fixed;border-collapse:collapse}pre{white-space:pre-wrap;padding:11px 13px;border-radius:7px;background:${codeBg};font:12.5px/1.55 "SF Mono","Cascadia Mono",Consolas,monospace}code{padding:1px 5px;border-radius:4px;background:${codeBg};font-family:"SF Mono","Cascadia Mono",Consolas,monospace;font-size:.9em}blockquote{margin:10px 0;padding:2px 0 2px 13px;border-left:2.5px solid ${quoteBorder};color:${quoteText}}hr{border:0;border-top:1px solid ${hrColor};margin:14px 0}a{color:${linkColor};text-decoration:none}a:hover{text-decoration:underline}`;
  return {
    blocked,
    explicitColors,
    hasVisibleContent,
    srcdoc: `<!doctype html><html><head><meta charset="utf-8"><meta http-equiv="Content-Security-Policy" content="${csp}"><meta name="referrer" content="no-referrer"><style>${css}</style></head><body>${t.innerHTML}</body></html>`,
  };
}

const BLOCK_TAGS = new Set([
  "p",
  "div",
  "section",
  "article",
  "header",
  "footer",
  "main",
  "aside",
  "blockquote",
  "pre",
  "h1",
  "h2",
  "h3",
  "h4",
  "h5",
  "h6",
  "li",
  "tr",
  "dt",
  "dd",
  "hr",
]);

/**
 * Extracts full paragraph-preserving plain text from an HTML email via DOMPurify
 * (never truncates to 200 chars like list preview), used for Forwarding and Copy Body.
 */
export function extractSanitizedPlainText(raw: string): string {
  if (!raw.trim()) return "";
  const clean = DOMPurify.sanitize(raw, {
    ALLOWED_TAGS: tags,
    ALLOWED_ATTR: ["href"],
    FORBID_TAGS: forbidden,
  });
  const t = document.createElement("template");
  t.innerHTML = clean;
  const out: string[] = [];
  const walk = (node: Node) => {
    if (node.nodeType === Node.TEXT_NODE) {
      const txt = (node.textContent || "").replace(/\s+/g, " ");
      if (txt) out.push(txt);
      return;
    }
    if (node.nodeType !== Node.ELEMENT_NODE) return;
    const el = node as Element;
    const tag = el.localName.toLowerCase();
    if (tag === "br") {
      out.push("\n");
      return;
    }
    if (tag === "hr") {
      out.push("\n---\n");
      return;
    }
    if (tag === "li") out.push("\n• ");
    else if (BLOCK_TAGS.has(tag)) out.push("\n");
    for (const child of el.childNodes) walk(child);
    if (tag === "td" || tag === "th") out.push("\t");
    else if (BLOCK_TAGS.has(tag)) out.push("\n");
  };
  for (const child of t.content.childNodes) walk(child);
  return out
    .join("")
    .replace(/[ \t]+\n/g, "\n")
    .replace(/\n[ \t]+/g, "\n")
    .replace(/\n{3,}/g, "\n\n")
    .trim();
}
