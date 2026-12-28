<script setup lang="ts">
import {
  computed,
  nextTick,
  onBeforeUnmount,
  onMounted,
  ref,
  watch,
} from "vue";
import MessageBody from "./MessageBody.vue";
import EmojiPicker from "./EmojiPicker.vue";
import Icon from "./Icon.vue";
import {
  action,
  clearQuickDraftIfUnchanged,
  cloudOwnerKey,
  conversationThread,
  copy,
  copyJwt,
  destroy,
  downloadCloudAttachment,
  extractEmailAddr,
  filter,
  findSameDomainTempConflicts,
  forwardMail,
  isOutgoingMail,
  isStarred,
  mark,
  notify,
  open,
  openCompose,
  ownAddressOf,
  peerAddressOf,
  rawCloudOwner,
  registerMenuDismisser,
  remove,
  s,
  selected as m,
  selectMail,
  sendEmail,
  setQuickDraft,
  setReaderMode,
  toggleStar,
  visible,
} from "../stores/app";
import {
  avatarStyle,
  codeOf,
  formatBytes,
  isSendDelayed,
  isSendFailed,
  keyedRows,
  keyOf,
  safeLink,
  sender,
  senderInitial,
  sendStatusLabel,
  sourceLabel,
  timeOf,
} from "../mail-format";
import { extractSanitizedPlainText } from "../safe-mail";
import type { UnifiedMail } from "../types/mail";

const emit = defineEmits<{ shortcut: [event: KeyboardEvent] }>();

const readerRef = ref<HTMLElement>();
const readerWidth = ref(640);
const forceLightPaper = ref(false);
const copiedField = ref("");
const quickInput = ref<HTMLTextAreaElement>();
const quickAccount = ref<HTMLSelectElement>();
const chatScroll = ref<HTMLElement>();
const docScroll = ref<HTMLElement>();
const isNearBottom = ref(true);
const hasUnseenNew = ref(false);
const manualReplyAccountId = ref<number | null>(null);
const headerMoreMenu = ref<{ x: number; y: number } | null>(null);
const tempFooterMenu = ref<{ x: number; y: number } | null>(null);
let copyTimer: ReturnType<typeof setTimeout> | undefined;
let ro: ResizeObserver | null = null;

function focusQuickReply() {
  if (!m.value || m.value.source !== "cloud") return;
  void nextTick(() => {
    if (quickAccount.value && !replyContext.value?.account) quickAccount.value.focus();
    else quickInput.value?.focus();
  });
}

function blurQuickReply() {
  const active = document.activeElement;
  if (!(active instanceof HTMLElement)) return false;
  if (active !== quickInput.value && active !== quickAccount.value) return false;
  active.blur();
  return true;
}

defineExpose({ focusQuickReply, blurQuickReply });

function flashCopied(tag: string) {
  copiedField.value = tag;
  clearTimeout(copyTimer);
  copyTimer = setTimeout(() => {
    copiedField.value = "";
  }, 1500);
}

const isCompactHeader = computed(
  () => readerWidth.value > 0 && readerWidth.value < 500,
);

const peerAddress = computed(() => (m.value ? peerAddressOf(m.value) : ""));

const peerName = computed(() => {
  const cur = m.value;
  if (!cur) return "";
  if (!isOutgoingMail(cur)) return sender(cur);
  const incoming = conversationThread.value.find(
    (item) => item.direction === "in",
  );
  if (incoming) return sender(incoming.mail);
  const addr = peerAddress.value;
  const at = addr.indexOf("@");
  return at > 0 ? addr.slice(0, at) : addr || "收件人";
});

const peerInitial = computed(
  () => Array.from(peerName.value)[0]?.toUpperCase() || "?",
);

const headerChannelShort = computed(() => {
  const cur = m.value;
  if (!cur) return "";
  if (cur.source === "temp") return cur.tempAddress || "临时邮箱";
  return sourceLabel(cur, isOutgoingMail(cur));
});

const hasAnyHtml = computed(() =>
  useDocView.value
    ? Boolean(m.value?.html)
    : conversationThread.value.some((item) => Boolean(item.mail.html)),
);

const totalPeerCount = computed(() => {
  const cur = m.value;
  if (!cur) return 0;
  if (s.readerMode === "chat") return conversationThread.value.length;
  const peer = peerAddressOf(cur);
  const curOwn = ownAddressOf(cur);
  if (!peer || !curOwn) return 1;
  const keys = new Set<string>([keyOf(cur)]);
  for (const x of [...s.inboxPool, ...s.mails, ...s.sentPool]) {
    if (x.source !== cur.source) continue;
    if (cur.source === "temp" && x.tempAddress !== cur.tempAddress) continue;
    if (peerAddressOf(x) !== peer) continue;
    const xOwn = ownAddressOf(x);
    if (!xOwn || xOwn !== curOwn) continue;
    keys.add(keyOf(x));
  }
  return keys.size;
});

function dayKey(ts: number): string {
  if (!ts) return "unknown";
  const d = new Date(ts);
  return `${d.getFullYear()}-${d.getMonth()}-${d.getDate()}`;
}

function dayLabel(ts: number): string {
  if (!ts) return "未知日期";
  const d = new Date(ts);
  const now = new Date();
  if (d.toDateString() === now.toDateString()) return "今天";
  const yest = new Date(now);
  yest.setDate(now.getDate() - 1);
  if (d.toDateString() === yest.toDateString()) return "昨天";
  if (d.getFullYear() === now.getFullYear()) {
    return `${d.getMonth() + 1}月${d.getDate()}日`;
  }
  return `${d.getFullYear()}年${d.getMonth() + 1}月${d.getDate()}日`;
}

function bubbleClock(mail: UnifiedMail): string {
  if (!mail.timestampMs) return "";
  return new Date(mail.timestampMs).toLocaleTimeString([], {
    hour: "2-digit",
    minute: "2-digit",
    hour12: false,
  });
}

function normalizeSubject(subj: string): string {
  return subj.replace(/^(?:(?:re|fwd|fw|回复|转发)\s*[:：]\s*)+/gi, "").trim();
}

function isRichMail(mail: UnifiedMail): boolean {
  const html = mail.html.trim();
  if (!html) return false;
  if (html.length > 900) return true;
  if (
    /<(?:table|img|h[1-6]|ul|ol|blockquote|pre|hr|section|article|header|footer|figure|svg|style|a\b|strong\b|b\b)\b/i.test(
      html,
    )
  ) {
    return true;
  }
  return simpleTextOf(mail).length > 520;
}

// Open standalone mail as a document. Keep the chosen view for threads.
const useDocView = computed(
  () => !!m.value && (s.readerMode === "single" || totalPeerCount.value <= 1),
);

function onModeKeydown(e: KeyboardEvent) {
  if (e.isComposing || e.altKey || e.ctrlKey || e.metaKey || e.shiftKey) return;
  if (!["ArrowLeft", "ArrowRight", "Home", "End"].includes(e.key)) return;
  e.preventDefault();
  const group = e.currentTarget as HTMLElement;
  if (e.key === "Home") setReaderMode("chat");
  else if (e.key === "End") setReaderMode("single");
  else setReaderMode(s.readerMode === "single" ? "chat" : "single");
  void nextTick(() => group.querySelector<HTMLElement>('[aria-selected="true"]')?.focus());
}

function simpleTextOf(mail: UnifiedMail): string {
  if (mail.text.trim()) return mail.text.trim();
  if (!mail.html.trim()) return "";
  return extractSanitizedPlainText(mail.html);
}

function isEmojiOnly(text: string): boolean {
  const clean = text.trim();
  if (!clean || clean.length > 16) return false;
  const stripped = clean.replace(/[\s\uFE0F\u200D]/g, "");
  if (!stripped) return false;
  const chars = Array.from(stripped);
  return (
    chars.length >= 1 &&
    chars.length <= 3 &&
    chars.every((ch) => /\p{Extended_Pictographic}/u.test(ch))
  );
}

function textParts(text: string): string[] {
  return text.split(/(https:\/\/[^\s<>"（）]+)/gi);
}

interface RenderBubble {
  mail: UnifiedMail;
  key: string;
  direction: "in" | "out";
  showDate: boolean;
  dateText: string;
  isFirstInGroup: boolean;
  isLastInGroup: boolean;
  isSelected: boolean;
  rich: boolean;
  inlineMeta: boolean;
  emojiOnly: boolean;
  plainText: string;
  subjectLabel: string;
  code: string;
  verifyLink: string;
  clock: string;
  attachments: { row: UnifiedMail["attachments"][number]; key: string }[];
}

const renderBubbles = computed<RenderBubble[]>(() => {
  const list = conversationThread.value;
  const selKey = m.value ? keyOf(m.value) : "";
  let prevDay = "";
  const seenSubjects = new Set<string>();

  return list.map((item, idx) => {
    const mail = item.mail;
    const prev = list[idx - 1];
    const next = list[idx + 1];
    const dk = dayKey(mail.timestampMs);
    const showDate = dk !== prevDay;
    prevDay = dk;

    const samePrevGroup = !showDate && prev?.direction === item.direction;
    const nextSameDay = next ? dayKey(next.mail.timestampMs) === dk : false;
    const sameNextGroup = nextSameDay && next?.direction === item.direction;

    const rawSubj = (mail.subject || "").trim();
    const normSubj = normalizeSubject(rawSubj);
    const isEmptySubj =
      !normSubj || normSubj === "无主题" || normSubj === "(无主题)";
    const meaningfulSubj =
      !isEmptySubj && !seenSubjects.has(normSubj.toLowerCase());
    if (!isEmptySubj) seenSubjects.add(normSubj.toLowerCase());

    const rich = isRichMail(mail);
    const plainText = rich ? "" : simpleTextOf(mail);
    const atts = keyedRows(
      mail.attachments ?? [],
      (a) => a.key || JSON.stringify([a.filename, a.mimeType, a.size]),
    );
    const emojiOnly =
      !rich && !meaningfulSubj && !atts.length && isEmojiOnly(plainText);
    const failedOut = item.direction === "out" && isSendFailed(mail);
    const inlineMeta = !rich && !atts.length && !emojiOnly && !failedOut;

    return {
      mail,
      key: keyOf(mail),
      direction: item.direction,
      showDate,
      dateText: dayLabel(mail.timestampMs),
      isFirstInGroup: !samePrevGroup,
      isLastInGroup: !sameNextGroup,
      isSelected: keyOf(mail) === selKey,
      rich,
      inlineMeta,
      emojiOnly,
      plainText,
      subjectLabel: meaningfulSubj ? rawSubj : "",
      code: codeOf(mail),
      verifyLink: safeLink(mail.authLink, true),
      clock: bubbleClock(mail),
      attachments: atts,
    };
  });
});

const singleMailMeta = computed(() => {
  const cur = m.value;
  if (!cur) return null;
  const atts = keyedRows(
    cur.attachments ?? [],
    (a) => a.key || JSON.stringify([a.filename, a.mimeType, a.size]),
  );
  return {
    key: keyOf(cur),
    subject: (cur.subject || "").trim() || "无主题",
    fromName: sender(cur),
    fromAddr: cur.senderAddress || "",
    toAddr: cur.recipient || cur.tempAddress || "",
    date: timeOf(cur, true),
    displayDate: cur.date
      ? new Date(cur.timestampMs).toLocaleString("zh-CN", {
          dateStyle: "medium",
          timeStyle: "short",
          hour12: false,
        })
      : "时间未知",
    code: codeOf(cur),
    verifyLink: safeLink(cur.authLink, true),
    attachments: atts,
  };
});

function onStreamScroll() {
  const el = chatScroll.value;
  if (!el) return;
  const distFromBottom = el.scrollHeight - el.scrollTop - el.clientHeight;
  isNearBottom.value = distFromBottom < 84;
  if (isNearBottom.value) hasUnseenNew.value = false;
}

function scrollToBottom(behavior: ScrollBehavior = "smooth") {
  hasUnseenNew.value = false;
  void nextTick(() => {
    const container = chatScroll.value;
    if (!container) return;
    const reduceMotion = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    container.scrollTo({ top: container.scrollHeight, behavior: reduceMotion ? "auto" : behavior });
    isNearBottom.value = true;
  });
}

function scrollToTarget(behavior: ScrollBehavior = "auto") {
  void nextTick(() => {
    const container = chatScroll.value;
    if (!container) return;
    const curKey = m.value ? keyOf(m.value) : "";
    const lastKey = renderBubbles.value[renderBubbles.value.length - 1]?.key;
    if (!curKey || curKey === lastKey) {
      container.scrollTo({ top: container.scrollHeight, behavior });
      isNearBottom.value = true;
      return;
    }
    const el = container.querySelector<HTMLElement>(
      `[data-bubble-key="${CSS.escape(curKey)}"]`,
    );
    if (el) {
      el.scrollIntoView({ block: "center", behavior });
      onStreamScroll();
    } else {
      container.scrollTo({ top: container.scrollHeight, behavior });
      isNearBottom.value = true;
    }
  });
}

watch(
  () =>
    [
      m.value ? keyOf(m.value) : "",
      useDocView.value,
      conversationThread.value.length,
    ] as const,
  ([nextKey, nextIsDoc, nextLen], prev) => {
    const mailChanged = nextKey !== prev?.[0];
    const viewChanged = nextIsDoc !== prev?.[1];
    const lenChanged = nextLen !== prev?.[2];

    if (mailChanged) {
      forceLightPaper.value = false;
      copiedField.value = "";
      manualReplyAccountId.value = null;
      headerMoreMenu.value = null;
      tempFooterMenu.value = null;
      hasUnseenNew.value = false;
      isNearBottom.value = true;
      void nextTick(() => resizeQuickInput());
    }

    if (nextIsDoc) {
      // Always reset Single-Mail Document View scroll to top when switching emails or entering doc view!
      if (mailChanged || viewChanged || !prev) {
        void nextTick(() => {
          if (docScroll.value) docScroll.value.scrollTop = 0;
        });
      }
      return;
    }

    if (mailChanged || viewChanged || !prev) {
      scrollToTarget("auto");
    } else if (lenChanged && nextLen > (prev?.[2] ?? 0)) {
      if (isNearBottom.value) {
        scrollToBottom("smooth");
      } else {
        hasUnseenNew.value = true;
      }
    }
  },
  { immediate: true },
);

function selectBubble(mail: UnifiedMail) {
  selectMail(mail);
}

function replySubject(raw: string): string {
  const clean = (raw || "").trim();
  if (!clean || clean === "无主题" || clean === "(无主题)") {
    return "Re: (无主题)";
  }
  return /^re:/i.test(clean) ? clean : `Re: ${clean}`;
}

/**
 * Strictly resolved own reply account derived ONLY from the selected mail's own `accountId`
 * or matching alias address — ZERO implicit fallback to `s.accounts[0]`.
 */
const resolvedReplyAccount = computed(() => {
  const mail = m.value;
  if (!mail || mail.source !== "cloud") return null;
  if (mail.accountId !== null) {
    const found = s.accounts.find((a) => a.accountId === mail.accountId);
    if (found) return found;
  }
  const ownSet = new Map(s.accounts.map((a) => [a.email.toLowerCase(), a]));
  if (isOutgoingMail(mail)) {
    const snd = ownSet.get(extractEmailAddr(mail.senderAddress));
    if (snd) return snd;
    const rec = ownSet.get(extractEmailAddr(mail.recipient));
    if (rec) return rec;
  } else {
    const rec = ownSet.get(extractEmailAddr(mail.recipient));
    if (rec) return rec;
    const snd = ownSet.get(extractEmailAddr(mail.senderAddress));
    if (snd) return snd;
  }
  return null;
});

const replyContext = computed(() => {
  const mail = m.value;
  if (!mail || mail.source !== "cloud") return null;
  const picked =
    resolvedReplyAccount.value ??
    (manualReplyAccountId.value !== null
      ? s.accounts.find((a) => a.accountId === manualReplyAccountId.value) ??
        null
      : null);
  const rawSubj = (mail.subject || "").trim();
  const normSubj = normalizeSubject(rawSubj);
  const hasSubject = Boolean(
    normSubj && normSubj !== "无主题" && normSubj !== "(无主题)",
  );
  return {
    mail,
    draftKey: `${cloudOwnerKey() || "_cloud"}|${keyOf(mail)}`,
    ownerKey: rawCloudOwner(),
    cloudEpoch: s.cfg.cloudEpoch ?? null,
    account: picked,
    needsAccountPick: resolvedReplyAccount.value === null && s.accounts.length > 0,
    replyEmailId: mail.id > 0 ? mail.id : null,
    to: peerAddress.value,
    subject: replySubject(mail.subject),
    hasSubject,
    subjectDisplay: hasSubject ? rawSubj : "",
  };
});

function sendFailureHint(mail: UnifiedMail): string {
  const base = (mail.sendError || "").trim() || "收件人不存在或被邮局退回";
  const sameDom = findSameDomainTempConflicts(
    mail.senderAddress,
    mail.recipient ? mail.recipient.split(/[,;]+/) : [],
  );
  if (sameDom.length) {
    return `${base} · 同根域名临时地址会被主力邮局判为站内互发，请改用「随机二级子域」临时邮箱。`;
  }
  return base;
}

const quickSameDomainTempHits = computed(() => {
  const ctx = replyContext.value;
  if (!ctx?.account || !ctx.to) return [];
  return findSameDomainTempConflicts(ctx.account.email, [ctx.to]);
});

const quickText = computed({
  get: () => {
    const key = replyContext.value?.draftKey;
    return key ? s.quickDrafts[key] ?? "" : "";
  },
  set: (val: string) => {
    const key = replyContext.value?.draftKey;
    if (key) setQuickDraft(key, val);
  },
});

function resizeQuickInput() {
  const el = quickInput.value;
  if (!el) return;
  el.style.height = "auto";
  el.style.height = `${Math.min(116, Math.max(22, el.scrollHeight))}px`;
}

async function copyField(text: string, tag: string, secret = false) {
  if (!text) return;
  const ok = await copy(text, secret);
  if (ok) flashCopied(tag);
}

async function copyPeerAddr() {
  await copyField(peerAddress.value, "peer");
}

async function copyMailBody(mail: UnifiedMail) {
  const text = (
    mail.text.trim() ||
    extractSanitizedPlainText(mail.html) ||
    mail.subject ||
    ""
  ).trim();
  await copyField(text, `body:${keyOf(mail)}`);
}

async function copyMailCode(mail: UnifiedMail, code: string) {
  await copyField(code, `code:${keyOf(mail)}`, true);
}

async function copyMailLink(mail: UnifiedMail, link: string) {
  // Verification / magic login links are sensitive secrets — keep out of clipboard history.
  await copyField(link, `link:${keyOf(mail)}`, true);
}

async function copyTempAddress(addr: string) {
  await copyField(addr, "tempAddr");
}

async function copyTempJwt(addr: string) {
  const ok = await copyJwt(addr);
  if (ok) flashCopied("jwt");
}

async function download(key: string, name: string) {
  await action(async () =>
    notify(`已保存至 ${await downloadCloudAttachment(key, name)}`),
  );
}

function expandToCompose() {
  const ctx = replyContext.value;
  if (!ctx) return;
  openCompose({
    accountId: ctx.account?.accountId ?? null,
    sendType: ctx.replyEmailId ? "reply" : "",
    replyEmailId: ctx.replyEmailId,
    to: ctx.to,
    subject: ctx.subject,
    text: quickText.value,
  });
}

async function submitQuickReply() {
  const ctx = replyContext.value;
  if (!ctx || s.sending) return;
  const sentDraftKey = ctx.draftKey;
  const sentRev = s.quickDraftRevs[sentDraftKey] ?? 0;
  const text = (s.quickDrafts[sentDraftKey] ?? "").trim();
  if (!text) return;
  if (!ctx.account) {
    notify("无法自动确定回复发件账号，请先在下方选择发件地址", "error");
    return;
  }
  if (!ctx.to) {
    expandToCompose();
    return;
  }
  const res = await sendEmail({
    accountId: ctx.account.accountId,
    name: ctx.account.name?.trim() || "",
    sendType: ctx.replyEmailId ? "reply" : "",
    replyEmailId: ctx.replyEmailId,
    to: [ctx.to],
    cc: [],
    bcc: [],
    subject: ctx.subject,
    text,
    attachments: [],
    expectedOwner: ctx.ownerKey,
    expectedEpoch: ctx.cloudEpoch,
  });
  if (res.ok) {
    // Only clear the exact draft version that was submitted — never wipe another email's draft
    // if the user switched emails while the send request was in flight, and NEVER clear on failure!
    clearQuickDraftIfUnchanged(sentDraftKey, sentRev);
    if (replyContext.value?.draftKey === sentDraftKey) {
      void nextTick(() => {
        resizeQuickInput();
        if (!useDocView.value) scrollToBottom("smooth");
      });
    }
  }
}

function onQuickKeydown(e: KeyboardEvent) {
  if (e.ctrlKey && e.key === "Enter" && !e.isComposing) {
    e.preventDefault();
    void submitQuickReply();
  }
}

function insertQuickEmoji(emoji: string) {
  const el = quickInput.value;
  if (!el) {
    quickText.value += emoji;
    return;
  }
  const start = el.selectionStart ?? quickText.value.length;
  const end = el.selectionEnd ?? start;
  quickText.value =
    quickText.value.slice(0, start) + emoji + quickText.value.slice(end);
  void nextTick(() => {
    resizeQuickInput();
    el.focus();
    const pos = start + emoji.length;
    el.setSelectionRange(pos, pos);
  });
}

function toggleHeaderMore(e: MouseEvent) {
  tempFooterMenu.value = null;
  if (headerMoreMenu.value) {
    headerMoreMenu.value = null;
    return;
  }
  const rect = (e.currentTarget as HTMLElement).getBoundingClientRect();
  headerMoreMenu.value = {
    x: Math.max(8, Math.min(rect.right - 180, window.innerWidth - 196)),
    y: Math.min(rect.bottom + 6, window.innerHeight - 230),
  };
}

function toggleTempFooterMore(e: MouseEvent) {
  headerMoreMenu.value = null;
  if (tempFooterMenu.value) {
    tempFooterMenu.value = null;
    return;
  }
  const rect = (e.currentTarget as HTMLElement).getBoundingClientRect();
  tempFooterMenu.value = {
    x: Math.max(8, Math.min(rect.left, window.innerWidth - 208)),
    y: Math.max(56, rect.top - 102),
  };
}

function onDocDown(e: MouseEvent) {
  const target = e.target as HTMLElement | null;
  if (headerMoreMenu.value && !target?.closest?.(".ctx-menu")) {
    headerMoreMenu.value = null;
  }
  if (tempFooterMenu.value && !target?.closest?.(".ctx-menu")) {
    tempFooterMenu.value = null;
  }
}

let stopMenuDismiss: (() => void) | undefined;

onMounted(() => {
  document.addEventListener("mousedown", onDocDown);
  stopMenuDismiss = registerMenuDismisser(() => {
    const had = Boolean(headerMoreMenu.value || tempFooterMenu.value);
    headerMoreMenu.value = null;
    tempFooterMenu.value = null;
    return had;
  });
  if (readerRef.value && typeof ResizeObserver !== "undefined") {
    readerWidth.value = Math.round(readerRef.value.clientWidth);
    ro = new ResizeObserver((entries) => {
      const w = entries[0]?.contentRect?.width;
      if (w) readerWidth.value = Math.round(w);
    });
    ro.observe(readerRef.value);
  }
});

onBeforeUnmount(() => {
  stopMenuDismiss?.();
  document.removeEventListener("mousedown", onDocDown);
  ro?.disconnect();
  ro = null;
});
</script>
<template>
  <section ref="readerRef" class="reader">
    <div v-if="!m" key="empty" class="empty-state chat-stage mail-enter">
      <Icon class="empty-mail-icon" name="mail" :size="54" />
      <h2>{{ visible.length ? "未选择邮件" : "暂无邮件" }}</h2>
      <p class="empty-hint">
        {{ visible.length ? "选择左侧的邮件以查看内容" : "刷新收件箱，或切换到其他邮箱" }}
      </p>
      <div class="reader-shortcuts" aria-label="常用快捷键">
        <span><kbd>Ctrl K</kbd> 搜索</span>
        <span v-if="s.cfg.cloudMail"><kbd>Ctrl N</kbd> 写邮件</span>
        <span v-else><kbd>Ctrl R</kbd> 刷新</span>
      </div>
    </div>

    <div v-else class="reader-shell" :class="{ 'document-mode': useDocView }">
      <header class="chat-header" :class="{ compact: isCompactHeader }">
        <div v-if="useDocView" class="doc-origin">
          <Icon :name="m.source === 'temp' ? 'bolt' : 'inbox'" :size="16" />
          <span class="truncate">{{ m.source === "temp" ? "临时邮箱" : s.cfg.cloudMail?.label || "主力邮局" }}</span>
        </div>
        <div v-else class="chat-peer">
          <span
            class="avatar avatar-chat"
            :style="avatarStyle(peerName, m.source === 'temp')"
          >
            {{ peerInitial }}
          </span>
          <div class="chat-peer-meta">
            <div class="chat-peer-top">
              <strong class="truncate">{{ peerName }}</strong>
            </div>
            <div class="chat-peer-sub">
              <button
                v-if="peerAddress"
                type="button"
                class="chat-peer-addr"
                :class="{ copied: copiedField === 'peer' }"
                title="点击复制对方邮箱地址"
                @click="copyPeerAddr"
              >
                <span class="truncate">{{ peerAddress }}</span>
                <Icon
                  :name="copiedField === 'peer' ? 'check' : 'copy'"
                  :size="11"
                />
              </button>
              <span
                v-if="headerChannelShort && !isCompactHeader"
                class="chat-via truncate"
              >
                · {{ headerChannelShort }}
              </span>
              <span
                v-if="totalPeerCount > 1 && !isCompactHeader"
                class="chat-via tabular"
              >
                · {{ totalPeerCount }} 封往来
              </span>
            </div>
          </div>
        </div>

        <div class="chat-head-acts" role="group" aria-label="邮件操作">
          <div
            v-if="totalPeerCount > 1"
            class="chat-mode-switch mini-pills sliding"
            role="tablist"
            aria-label="阅读视图"
            :style="{ '--seg-idx': s.readerMode === 'chat' ? 0 : 1 }"
            @keydown="onModeKeydown"
          >
            <span class="seg-slider" aria-hidden="true" />
            <button
              type="button"
              role="tab"
              class="chat-mode-btn mini-pill"
              :class="{ active: s.readerMode === 'chat' }"
              :aria-selected="s.readerMode === 'chat'"
              :tabindex="s.readerMode === 'chat' ? 0 : -1"
              @click="setReaderMode('chat')"
            >
              对话
            </button>
            <button
              type="button"
              role="tab"
              class="chat-mode-btn mini-pill"
              :class="{ active: s.readerMode === 'single' }"
              :aria-selected="s.readerMode === 'single'"
              :tabindex="s.readerMode === 'single' ? 0 : -1"
              @click="setReaderMode('single')"
            >
              单封
            </button>
          </div>

          <button
            type="button"
            class="icon-btn chat-head-btn star-btn"
            :class="{ starred: isStarred(m) }"
            :title="isStarred(m) ? '取消收藏 (S)' : '收藏邮件 (S)'"
            :aria-label="isStarred(m) ? '取消收藏' : '收藏邮件'"
            @click="toggleStar(m)"
          >
            <Icon :name="isStarred(m) ? 'star-filled' : 'star'" :size="15" />
          </button>

          <button
            v-if="replyContext"
            type="button"
            class="icon-btn chat-head-btn"
            aria-label="快速回复"
            title="快速回复 (R)"
            @click="focusQuickReply"
          >
            <Icon name="reply" :size="16" />
          </button>
          <template v-if="!isCompactHeader">
            <button
              v-if="m.source === 'cloud'"
              type="button"
              class="icon-btn chat-head-btn"
              title="转发当前邮件"
              aria-label="转发当前邮件"
              @click="forwardMail(m)"
            >
              <Icon name="forward" :size="15" />
            </button>

            <button
              type="button"
              class="icon-btn chat-head-btn"
              title="复制正文"
              aria-label="复制正文"
              @click="copyMailBody(m)"
            >
              <Icon
                :name="copiedField === `body:${keyOf(m)}` ? 'check' : 'copy'"
                :size="14"
              />
            </button>

            <button
              v-if="s.resolvedTheme === 'dark' && hasAnyHtml"
              type="button"
              class="icon-btn chat-head-btn"
              :title="forceLightPaper ? '切换回暗色正文' : '切换为白纸正文'"
              aria-label="切换正文底色"
              @click="forceLightPaper = !forceLightPaper"
            >
              <Icon :name="forceLightPaper ? 'moon' : 'sun'" :size="15" />
            </button>

            <button
              type="button"
              class="icon-btn chat-head-btn"
              :disabled="!m.unread"
              :title="m.unread ? '标为已读' : '已读'"
              :aria-label="m.unread ? '标为已读' : '已读'"
              @click="mark(m)"
            >
              <Icon name="check" :size="15" />
            </button>

            <button
              type="button"
              class="icon-btn chat-head-btn danger-hover"
              title="删除邮件"
              aria-label="删除邮件"
              @click="remove(m)"
            >
              <Icon name="trash" :size="15" />
            </button>
          </template>

          <button
            v-else
            type="button"
            class="icon-btn chat-head-btn"
            title="更多邮件操作"
            aria-label="更多邮件操作"
            @click="toggleHeaderMore"
          >
            <Icon name="more" :size="15" />
          </button>
        </div>
      </header>

      <div class="chat-body-shell chat-stage">
        <!-- Top-Aligned Single-Mail Document Mode (also automatic for isolated rich HTML mails) -->
        <div
          v-if="useDocView && singleMailMeta"
          ref="docScroll"
          class="doc-scroll scroll"
        >
          <article :key="singleMailMeta.key" class="doc-card">
            <header class="doc-head">
              <h1 class="doc-subject">{{ singleMailMeta.subject }}</h1>
              <div class="doc-envelope">
                <span
                  class="avatar"
                  :style="avatarStyle(singleMailMeta.fromName, m.source === 'temp')"
                  aria-hidden="true"
                >
                  {{ senderInitial(m) }}
                </span>
                <dl class="doc-meta-grid">
                  <div class="doc-meta-row">
                    <dt class="sr-only">发件人</dt>
                    <dd>
                      <button
                        type="button"
                        class="doc-addr-btn"
                        :class="{ copied: copiedField === 'doc-from' }"
                        :title="
                          singleMailMeta.fromAddr
                            ? `点击复制 ${singleMailMeta.fromAddr}`
                            : undefined
                        "
                        @click="
                          singleMailMeta.fromAddr &&
                            copyField(singleMailMeta.fromAddr, 'doc-from')
                        "
                      >
                        <span>
                          <strong>{{ singleMailMeta.fromName }}</strong>
                          <template
                            v-if="
                              singleMailMeta.fromAddr &&
                              singleMailMeta.fromAddr !== singleMailMeta.fromName
                            "
                          >
                            &lt;{{ singleMailMeta.fromAddr }}&gt;
                          </template>
                        </span>
                        <Icon
                          v-if="singleMailMeta.fromAddr"
                          :name="copiedField === 'doc-from' ? 'check' : 'copy'"
                          :size="11"
                        />
                      </button>
                    </dd>
                  </div>
                  <div v-if="singleMailMeta.toAddr" class="doc-meta-row">
                    <dt>发送至</dt>
                    <dd>
                      <button
                        type="button"
                        class="doc-addr-btn"
                        :class="{ copied: copiedField === 'doc-to' }"
                        :title="`点击复制 ${singleMailMeta.toAddr}`"
                        @click="copyField(singleMailMeta.toAddr, 'doc-to')"
                      >
                        <span>{{ singleMailMeta.toAddr }}</span>
                        <Icon
                          :name="copiedField === 'doc-to' ? 'check' : 'copy'"
                          :size="11"
                        />
                      </button>
                    </dd>
                  </div>
                </dl>
                <div class="doc-stamp">
                  <time class="doc-date tabular" :title="singleMailMeta.date">
                    {{ singleMailMeta.displayDate }}
                  </time>
                  <span v-if="isOutgoingMail(m) && !isSendFailed(m) && !isSendDelayed(m)">
                    {{ sendStatusLabel(m) }}
                  </span>
                </div>
              </div>
            </header>

            <div
              v-if="isOutgoingMail(m) && isSendFailed(m)"
              class="doc-send-alert failed"
              role="status"
            >
              <Icon name="alert" :size="15" />
              <div class="doc-send-alert-copy">
                <strong>{{ sendStatusLabel(m) }}</strong>
                <small>{{ sendFailureHint(m) }}</small>
              </div>
            </div>

            <div
              v-else-if="isOutgoingMail(m) && isSendDelayed(m)"
              class="doc-send-alert delayed"
              role="status"
            >
              <Icon name="alert" :size="15" />
              <div class="doc-send-alert-copy">
                <strong>投递延迟</strong>
                <small>{{ m.sendError || "对方邮局暂未确认接收，邮局会自动重试。" }}</small>
              </div>
            </div>

            <div v-if="singleMailMeta.code" class="bubble-otp doc-otp">
              <div class="bubble-otp-left">
                <Icon name="key" :size="14" class="otp-glyph" />
                <span class="bubble-otp-label">验证码</span>
                <strong class="bubble-otp-val mono">
                  {{ singleMailMeta.code }}
                </strong>
              </div>
              <button
                type="button"
                class="tonal bubble-mini-btn"
                @click="copyMailCode(m, singleMailMeta.code)"
              >
                <Icon
                  :name="
                    copiedField === `code:${singleMailMeta.key}`
                      ? 'check'
                      : 'copy'
                  "
                  :size="12"
                />
                <span>{{
                  copiedField === `code:${singleMailMeta.key}`
                    ? "已复制"
                    : "安全复制"
                }}</span>
              </button>
            </div>

            <div
              v-if="singleMailMeta.verifyLink"
              class="bubble-otp bubble-link-row doc-otp"
            >
              <div class="bubble-otp-left">
                <Icon name="external" :size="13" class="otp-glyph" />
                <span class="bubble-otp-label">验证链接</span>
                <small class="muted truncate bubble-link-url">
                  {{ singleMailMeta.verifyLink }}
                </small>
              </div>
              <div class="row" style="gap: 4px; flex: none">
                <button
                  type="button"
                  class="ghost bubble-mini-btn"
                  title="安全复制验证链接（不写入剪贴板历史）"
                  @click="copyMailLink(m, singleMailMeta.verifyLink)"
                >
                  <Icon
                    :name="
                      copiedField === `link:${singleMailMeta.key}`
                        ? 'check'
                        : 'copy'
                    "
                    :size="12"
                  />
                </button>
                <button
                  type="button"
                  class="tonal bubble-mini-btn"
                  @click="open(singleMailMeta.verifyLink)"
                >
                  <span>打开</span>
                  <Icon name="external" :size="11" />
                </button>
              </div>
            </div>

            <div class="doc-body">
              <MessageBody
                :mail="m"
                :force-light="forceLightPaper"
                :embedded="true"
                @shortcut="emit('shortcut', $event)"
              />
            </div>

            <div
              v-if="singleMailMeta.attachments.length"
              class="bubble-atts doc-atts"
            >
              <div
                v-for="{ row: a, key: aKey } in singleMailMeta.attachments"
                :key="aKey"
                class="bubble-att-row"
              >
                <span class="bubble-att-icon">
                  <Icon name="paperclip" :size="13" />
                </span>
                <div class="bubble-att-info">
                  <b class="truncate">{{ a.filename || "未命名附件" }}</b>
                  <small class="muted">{{ formatBytes(a.size) }}</small>
                </div>
                <button
                  v-if="m.source === 'cloud' && a.key"
                  type="button"
                  class="ghost bubble-mini-btn"
                  @click="download(a.key, a.filename)"
                >
                  <Icon name="download" :size="13" />
                </button>
                <button
                  v-else-if="m.source === 'temp' && s.cfg.tempMail"
                  type="button"
                  class="ghost bubble-mini-btn"
                  @click="open(s.cfg.tempMail!.url)"
                >
                  <Icon name="external" :size="12" />
                </button>
              </div>
            </div>
          </article>
        </div>

        <!-- Chat Conversation Mode -->
        <div
          v-else
          ref="chatScroll"
          class="chat-stream scroll"
          @scroll.passive="onStreamScroll"
        >
          <div class="chat-feed">
            <template v-for="b in renderBubbles" :key="b.key">
              <div v-if="b.showDate" class="chat-date-divider">
                <span class="chat-date-pill">{{ b.dateText }}</span>
              </div>

              <div
                class="chat-msg-row"
                :class="[
                  b.direction,
                  {
                    'group-first': b.isFirstInGroup,
                    'group-last': b.isLastInGroup,
                  },
                ]"
                :data-bubble-key="b.key"
              >
                <div v-if="b.direction === 'in'" class="chat-avatar-col">
                  <span
                    v-if="b.isLastInGroup"
                    class="avatar avatar-bubble"
                    :style="
                      avatarStyle(sender(b.mail), b.mail.source === 'temp')
                    "
                  >
                    {{ senderInitial(b.mail) }}
                  </span>
                </div>

                <article
                  class="chat-bubble"
                  :class="[
                    b.direction,
                    {
                      rich: b.rich,
                      'has-inline-meta': b.inlineMeta,
                      'emoji-bubble': b.emojiOnly,
                      'send-failed': b.direction === 'out' && isSendFailed(b.mail),
                      'tail-in': b.direction === 'in' && b.isLastInGroup,
                      'tail-out': b.direction === 'out' && b.isLastInGroup,
                      selected: b.isSelected && renderBubbles.length > 1,
                    },
                  ]"
                  @click="selectBubble(b.mail)"
                >
                  <div v-if="b.subjectLabel" class="bubble-subject">
                    <span>{{ b.subjectLabel }}</span>
                  </div>

                  <div v-if="b.code" class="bubble-otp">
                    <div class="bubble-otp-left">
                      <Icon name="key" :size="14" class="otp-glyph" />
                      <span class="bubble-otp-label">验证码</span>
                      <strong class="bubble-otp-val mono">{{ b.code }}</strong>
                    </div>
                    <button
                      type="button"
                      class="tonal bubble-mini-btn"
                      @click.stop="copyMailCode(b.mail, b.code)"
                    >
                      <Icon
                        :name="
                          copiedField === `code:${b.key}` ? 'check' : 'copy'
                        "
                        :size="12"
                      />
                      <span>{{
                        copiedField === `code:${b.key}` ? "已复制" : "复制"
                      }}</span>
                    </button>
                  </div>

                  <div v-if="b.verifyLink" class="bubble-otp bubble-link-row">
                    <div class="bubble-otp-left">
                      <Icon name="external" :size="13" class="otp-glyph" />
                      <span class="bubble-otp-label">验证链接</span>
                      <small class="muted truncate bubble-link-url">
                        {{ b.verifyLink }}
                      </small>
                    </div>
                    <div class="row" style="gap: 4px; flex: none">
                      <button
                        type="button"
                        class="ghost bubble-mini-btn"
                        title="安全复制验证链接（不写入剪贴板历史）"
                        @click.stop="copyMailLink(b.mail, b.verifyLink)"
                      >
                        <Icon
                          :name="
                            copiedField === `link:${b.key}` ? 'check' : 'copy'
                          "
                          :size="12"
                        />
                      </button>
                      <button
                        type="button"
                        class="tonal bubble-mini-btn"
                        @click.stop="open(b.verifyLink)"
                      >
                        <span>打开</span>
                        <Icon name="external" :size="11" />
                      </button>
                    </div>
                  </div>

                  <div v-if="b.rich" class="bubble-rich-body">
                    <MessageBody
                      :key="b.key"
                      :mail="b.mail"
                      :force-light="forceLightPaper"
                      :embedded="true"
                      compact
                      @shortcut="emit('shortcut', $event)"
                    />
                  </div>
                  <div
                    v-else
                    class="bubble-text"
                    :class="{ 'emoji-only': b.emojiOnly }"
                  >
                    <template
                      v-for="(part, i) in textParts(
                        b.plainText || '（无正文内容）',
                      )"
                      :key="i"
                    >
                      <a
                        v-if="safeLink(part, true)"
                        href="#"
                        @click.stop.prevent="open(part)"
                      >
                        {{ part }}
                      </a>
                      <template v-else>{{ part }}</template>
                    </template>
                    <span
                      v-if="b.inlineMeta"
                      class="bubble-meta-spacer"
                      aria-hidden="true"
                    >
                      <span v-if="isStarred(b.mail)">★</span>
                      <span v-if="b.direction === 'in' && b.mail.unread">未读</span>
                      <span>{{ b.clock }}</span>
                      <span v-if="b.direction === 'out'">✓</span>
                    </span>
                  </div>

                  <div v-if="b.attachments.length" class="bubble-atts">
                    <div
                      v-for="{ row: a, key: aKey } in b.attachments"
                      :key="aKey"
                      class="bubble-att-row"
                    >
                      <span class="bubble-att-icon">
                        <Icon name="paperclip" :size="13" />
                      </span>
                      <div class="bubble-att-info">
                        <b class="truncate">{{ a.filename || "未命名附件" }}</b>
                        <small class="muted">{{ formatBytes(a.size) }}</small>
                      </div>
                      <button
                        v-if="b.mail.source === 'cloud' && a.key"
                        type="button"
                        class="ghost bubble-mini-btn"
                        @click.stop="download(a.key, a.filename)"
                      >
                        <Icon name="download" :size="13" />
                      </button>
                      <button
                        v-else-if="b.mail.source === 'temp' && s.cfg.tempMail"
                        type="button"
                        class="ghost bubble-mini-btn"
                        @click.stop="open(s.cfg.tempMail!.url)"
                      >
                        <Icon name="external" :size="12" />
                      </button>
                    </div>
                  </div>

                  <div
                    v-if="b.direction === 'out' && isSendFailed(b.mail)"
                    class="bubble-error-strip"
                  >
                    <Icon name="alert" :size="12" />
                    <span>{{ sendFailureHint(b.mail) }}</span>
                  </div>

                  <div
                    class="bubble-meta"
                    :class="{
                      inline: b.inlineMeta,
                      'emoji-meta': b.emojiOnly,
                    }"
                  >
                    <Icon
                      v-if="isStarred(b.mail)"
                      name="star-filled"
                      :size="10.5"
                      class="star-indicator"
                    />
                    <span
                      v-if="b.direction === 'in' && b.mail.unread"
                      class="bubble-unread-tag"
                    >
                      未读
                    </span>
                    <span
                      v-if="b.direction === 'out' && isSendFailed(b.mail)"
                      class="bubble-fail-tag"
                      :title="sendFailureHint(b.mail)"
                    >
                      <Icon name="alert" :size="10.5" />
                      <span>{{ sendStatusLabel(b.mail) }}</span>
                    </span>
                    <span
                      v-else-if="b.direction === 'out' && isSendDelayed(b.mail)"
                      class="bubble-delay-tag"
                      title="投递延迟"
                    >
                      延迟
                    </span>
                    <time class="tabular">{{ b.clock }}</time>
                    <span
                      v-if="
                        b.direction === 'out' &&
                        !isSendFailed(b.mail) &&
                        !isSendDelayed(b.mail)
                      "
                      class="bubble-sent-tick"
                      :title="
                        b.mail.sendStatus === 2 ? '对方邮局已送达' : '邮局已受理'
                      "
                      :aria-label="
                        b.mail.sendStatus === 2 ? '对方邮局已送达' : '邮局已受理'
                      "
                    >
                      <Icon
                        :name="
                          b.mail.sendStatus === 2 ? 'check-double' : 'check'
                        "
                        :size="b.mail.sendStatus === 2 ? 12 : 11.5"
                      />
                    </span>
                  </div>
                </article>

                <div class="bubble-hover-acts">
                  <button
                    type="button"
                    class="bubble-hover-btn"
                    :class="{ starred: isStarred(b.mail) }"
                    :title="isStarred(b.mail) ? '取消收藏' : '收藏'"
                    @click.stop="toggleStar(b.mail)"
                  >
                    <Icon
                      :name="isStarred(b.mail) ? 'star-filled' : 'star'"
                      :size="12"
                    />
                  </button>
                  <button
                    type="button"
                    class="bubble-hover-btn"
                    title="复制"
                    @click.stop="copyMailBody(b.mail)"
                  >
                    <Icon
                      :name="
                        copiedField === `body:${b.key}` ? 'check' : 'copy'
                      "
                      :size="12"
                    />
                  </button>
                  <button
                    v-if="b.mail.source === 'cloud'"
                    type="button"
                    class="bubble-hover-btn"
                    title="转发"
                    @click.stop="forwardMail(b.mail)"
                  >
                    <Icon name="forward" :size="12" />
                  </button>
                  <button
                    v-if="b.mail.id > 0"
                    type="button"
                    class="bubble-hover-btn danger"
                    title="删除"
                    @click.stop="remove(b.mail)"
                  >
                    <Icon name="trash" :size="12" />
                  </button>
                </div>
              </div>
            </template>
          </div>
        </div>

        <Transition name="pop">
          <button
            v-if="!useDocView && hasUnseenNew"
            type="button"
            class="chat-new-pill"
            @click="scrollToBottom('smooth')"
          >
            <Icon name="arrow-down" :size="12" />
            <span>有新邮件</span>
          </button>
        </Transition>

        <footer v-if="m.tempAddress" class="tg-temp-footer reader-footer">
          <div class="row" style="gap: 6px">
            <button type="button" @click="copyTempAddress(m.tempAddress)">
              <Icon
                :name="copiedField === 'tempAddr' ? 'check' : 'copy'"
                :size="14"
              />
              <span>
                {{ copiedField === "tempAddr" ? "已复制地址" : "复制临时地址" }}
              </span>
            </button>
            <button
              type="button"
              class="ghost"
              title="凭证导出与本机移除"
              @click="toggleTempFooterMore"
            >
              <span>更多</span>
              <Icon name="chevron-down" :size="13" />
            </button>
          </div>
          <button
            type="button"
            class="danger-btn"
            @click="destroy(m.tempAddress)"
          >
            <Icon name="trash" :size="14" />
            <span>销毁临时邮箱</span>
          </button>
        </footer>

        <footer v-else-if="replyContext" class="tg-composer-wrap">
          <div v-if="s.uncertainSend" class="tg-uncertain-bar">
            <span class="truncate">{{ s.uncertainSend }}</span>
            <div class="row" style="gap: 6px; flex: none">
              <button
                type="button"
                class="tonal bubble-mini-btn"
                @click="
                  s.uncertainSend = '';
                  filter('cloud', null, '', 1);
                "
              >
                查看已发送
              </button>
              <button
                type="button"
                class="ghost bubble-mini-btn"
                @click="s.uncertainSend = ''"
              >
                知道了
              </button>
            </div>
          </div>

          <div class="tg-composer-card">
            <div class="tg-reply-context">
              <div class="tg-context-left">
                <Icon name="reply" :size="12" class="tg-context-icon" />
                <template v-if="replyContext.needsAccountPick">
                  <label class="tg-pick-label" for="quick-account-pick">
                    选择发件邮箱：
                  </label>
                  <select
                    id="quick-account-pick"
                    ref="quickAccount"
                    v-model="manualReplyAccountId"
                    class="tg-pick-select"
                  >
                    <option :value="null">请选择发件邮箱…</option>
                    <option
                      v-for="acc in s.accounts"
                      :key="acc.accountId"
                      :value="acc.accountId"
                    >
                      {{ acc.email }}
                    </option>
                  </select>
                </template>
                <template v-else>
                  <span
                    class="tg-context-pill truncate"
                    :title="`将使用 ${replyContext.account?.email || '未选择'} 发件`"
                  >
                    {{ replyContext.account?.email || "未确定账号" }}
                  </span>
                  <span
                    v-if="!useDocView && replyContext.hasSubject"
                    class="tg-context-subj truncate"
                    :title="replyContext.subjectDisplay"
                  >
                    · {{ replyContext.subjectDisplay }}
                  </span>
                </template>
              </div>
              <button
                type="button"
                class="ghost tg-expand-btn"
                title="展开完整写信弹窗（支持抄送、密送与附件）"
                aria-label="完整写信"
                @click="expandToCompose"
              >
                <Icon name="expand" :size="12" />
                <span>完整写信</span>
              </button>
            </div>

            <div
              v-if="quickSameDomainTempHits.length"
              class="tg-same-domain-warn"
              role="status"
            >
              <Icon name="alert" :size="12.5" />
              <span>
                同根域名临时地址会被主力邮局判为站内互发而退信，测试收信请改用「随机二级子域」临时邮箱。
              </span>
            </div>

            <div class="tg-composer-dock">
              <EmojiPicker :disabled="s.sending" @select="insertQuickEmoji" />
              <textarea
                ref="quickInput"
                v-model="quickText"
                rows="1"
                class="tg-dock-input scroll"
                :disabled="s.sending"
                :placeholder="`回复 ${peerName}…`"
                title="Ctrl+Enter 发送回复，Esc 返回列表"
                @input="resizeQuickInput"
                @keydown="onQuickKeydown"
              />
              <button
                type="button"
                class="primary tg-dock-send"
                :disabled="
                  s.sending || !quickText.trim() || !replyContext.account
                "
                title="发送回复 (Ctrl+Enter)"
                aria-label="发送回复"
                @click="submitQuickReply"
              >
                <Icon
                  :name="s.sending ? 'refresh' : 'send'"
                  :size="14"
                  :class="{ spin: s.sending }"
                />
              </button>
            </div>
          </div>
        </footer>
      </div>
    </div>

    <Teleport to="body">
      <Transition name="pop">
        <div
          v-if="headerMoreMenu && m"
          class="ctx-menu"
          :style="{
            left: headerMoreMenu.x + 'px',
            top: headerMoreMenu.y + 'px',
          }"
          role="menu"
        >
          <button
            v-if="m.source === 'cloud'"
            type="button"
            class="pop-menu-item"
            @click="
              forwardMail(m);
              headerMoreMenu = null;
            "
          >
            <Icon name="forward" :size="14" />
            <span>转发当前邮件</span>
          </button>
          <button
            type="button"
            class="pop-menu-item"
            @click="
              copyMailBody(m);
              headerMoreMenu = null;
            "
          >
            <Icon name="copy" :size="14" />
            <span>复制正文</span>
          </button>
          <button
            v-if="s.resolvedTheme === 'dark' && hasAnyHtml"
            type="button"
            class="pop-menu-item"
            @click="
              forceLightPaper = !forceLightPaper;
              headerMoreMenu = null;
            "
          >
            <Icon :name="forceLightPaper ? 'moon' : 'sun'" :size="14" />
            <span>{{
              forceLightPaper ? "切换回暗色正文" : "切换为白纸正文"
            }}</span>
          </button>
          <button
            v-if="m.unread"
            type="button"
            class="pop-menu-item"
            @click="
              mark(m);
              headerMoreMenu = null;
            "
          >
            <Icon name="check" :size="14" />
            <span>标为已读</span>
          </button>
          <span class="menu-sep" />
          <button
            type="button"
            class="pop-menu-item danger"
            @click="
              remove(m);
              headerMoreMenu = null;
            "
          >
            <Icon name="trash" :size="14" />
            <span>删除邮件</span>
          </button>
        </div>
      </Transition>
    </Teleport>

    <Teleport to="body">
      <Transition name="pop">
        <div
          v-if="tempFooterMenu && m?.tempAddress"
          class="ctx-menu"
          :style="{
            left: tempFooterMenu.x + 'px',
            top: tempFooterMenu.y + 'px',
          }"
          role="menu"
        >
          <button
            type="button"
            class="pop-menu-item"
            @click="
              copyTempJwt(m.tempAddress);
              tempFooterMenu = null;
            "
          >
            <Icon name="key" :size="14" />
            <span>安全复制凭证 (JWT)</span>
          </button>
          <button
            type="button"
            class="pop-menu-item"
            @click="
              destroy(m.tempAddress, true);
              tempFooterMenu = null;
            "
          >
            <Icon name="close" :size="14" />
            <span>仅从本机移除</span>
          </button>
        </div>
      </Transition>
    </Teleport>
  </section>
</template>
