import type { UnifiedMail } from "./types/mail";

export const keyOf = (m: UnifiedMail) =>
  JSON.stringify([m.source, m.tempAddress, m.id]);

// Metadata-only attachments and service errors can have identical records.
// Count within each identity so unrelated insertions don't change a row's key.
export function keyedRows<T>(rows: T[], identity: (row: T) => string) {
  const counts = new Map<string, number>();
  return rows.map((row) => {
    const id = identity(row);
    const occurrence = counts.get(id) ?? 0;
    counts.set(id, occurrence + 1);
    return { row, key: JSON.stringify([id, occurrence]) };
  });
}

export const sender = (m: UnifiedMail) =>
  m.sender || m.senderAddress || "未知发件人";

export const senderInitial = (m: UnifiedMail) =>
  Array.from(sender(m))[0]?.toUpperCase() || "?";

export function sourceLabel(m: UnifiedMail, sent: boolean) {
  if (m.source === "temp") return "临时";
  const address = (sent ? m.senderAddress : m.recipient).trim();
  const at = address.indexOf("@");
  return at > 0 ? address.slice(0, at) + "@" : "主力";
}

export function preview(m: UnifiedMail) {
  return (m.text || m.html.slice(0, 3000).replace(/<[^>]*>/g, " "))
    .replace(/\s+/g, " ")
    .trim()
    .slice(0, 200);
}

const keyword =
  /(?:验证码|校验码|verification code|security code|\bOTP\b|one-time(?: password| code)?|passcode|login code)(?:\s+is\b)?[\s:：为是#-]{0,12}([A-Z0-9]{4,8})(?![A-Z0-9])/i;

export function codeOf(m: UnifiedMail) {
  if (m.code.trim()) return m.code.trim();
  const code = keyword.exec(`${m.subject} ${m.text || preview(m)}`)?.[1] || "";
  return /\d/.test(code) && !/^(?:19|20)\d{2}$/.test(code) ? code : "";
}

export function timeOf(m: UnifiedMail, full = false) {
  if (!m.date) return "时间未知";
  const d = new Date(m.timestampMs),
    today = new Date();
  if (full) return d.toLocaleString();
  if (d.toDateString() === today.toDateString())
    return d.toLocaleTimeString([], {
      hour: "2-digit",
      minute: "2-digit",
      hour12: false,
    });
  return `${d.getFullYear() === today.getFullYear() ? "" : d.getFullYear() + "/"}${d.getMonth() + 1}/${d.getDate()}`;
}

export function formatBytes(bytes: number) {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

// Calibrated Morandi hues that adapt smoothly across Light and Dark surfaces.
export function avatarStyle(name: string, isTemp: boolean) {
  if (isTemp) {
    return { "--av-h": "194" } as Record<string, string>;
  }
  let h = 0;
  for (const c of name) h = (h * 31 + c.charCodeAt(0)) % 360;
  return { "--av-h": String(h) } as Record<string, string>;
}

export function safeLink(raw: string, httpsOnly = false) {
  const trimmed = raw.trim();
  // URL parsing can discard embedded controls or normalize backslashes.
  if (/[\\\u0000-\u001f\u007f-\u009f]/u.test(trimmed)) return "";
  try {
    const u = new URL(trimmed);
    if (
      !u.username &&
      !u.password &&
      (httpsOnly
        ? u.protocol === "https:"
        : ["https:", "http:", "mailto:"].includes(u.protocol))
    )
      return u.href;
  } catch {
    /* Relative and malformed links stay inert. */
  }
  return "";
}
