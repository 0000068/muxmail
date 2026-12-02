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

export function listPartyName(m: UnifiedMail, isSentView: boolean): string {
  if (!isSentView) return sender(m);
  const rec = (m.recipient || "").trim();
  if (!rec) return "未知收件人";
  return rec;
}

export function listPartyAvatarKey(m: UnifiedMail, isSentView: boolean): string {
  const name = listPartyName(m, isSentView);
  if (!isSentView) return name;
  const first = name.split(/[,;]+/)[0]?.trim() || name;
  const at = first.indexOf("@");
  return at > 0 ? first.slice(0, at) : first;
}

export function listPartyInitial(m: UnifiedMail, isSentView: boolean): string {
  return Array.from(listPartyName(m, isSentView))[0]?.toUpperCase() || "?";
}

export function emailDomain(raw: string): string {
  const m = raw.trim().match(/([a-zA-Z0-9._%+-]+@([a-zA-Z0-9.-]+\.[a-zA-Z]{2,}))/);
  return m ? m[2].toLowerCase() : "";
}

export function isSendFailed(m: UnifiedMail): boolean {
  return m.sendStatus === 3 || m.sendStatus === 4 || m.sendStatus === 8;
}

export function isSendDelayed(m: UnifiedMail): boolean {
  return m.sendStatus === 5;
}

export function sendStatusLabel(m: UnifiedMail): string {
  switch (m.sendStatus) {
    case 2:
      return "已送达";
    case 3:
      return "已退信";
    case 4:
      return "被拒收";
    case 5:
      return "投递延迟";
    case 8:
      return "发送失败";
    default:
      return "邮局已受理";
  }
}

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

// Curated Telegram/Apple-grade jewel gradients (crisp white initial, zero washed-out pastels).
const AVATAR_GRADIENTS: readonly [string, string][] = [
  ["#3B82F6", "#2563EB"], // Cobalt
  ["#6366F1", "#4F46E5"], // Indigo
  ["#10B981", "#059669"], // Emerald
  ["#F43F5E", "#E11D48"], // Rose
  ["#F59E0B", "#D97706"], // Amber
  ["#8B5CF6", "#7C3AED"], // Violet
  ["#0EA5E9", "#0284C7"], // Sky
  ["#EC4899", "#DB2777"], // Berry
];

export function avatarStyle(name: string, isTemp: boolean) {
  if (isTemp) {
    return {
      "--av-from": "#14B8A6",
      "--av-to": "#0D9488",
    } as Record<string, string>;
  }
  let h = 0;
  for (const c of name) h = (h * 31 + c.charCodeAt(0)) >>> 0;
  const [from, to] = AVATAR_GRADIENTS[h % AVATAR_GRADIENTS.length];
  return { "--av-from": from, "--av-to": to } as Record<string, string>;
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
