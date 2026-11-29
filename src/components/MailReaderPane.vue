<script setup lang="ts">
import { computed, nextTick, ref, watch } from "vue";
import MessageBody from "./MessageBody.vue";
import EmojiPicker from "./EmojiPicker.vue";
import Icon from "./Icon.vue";
import { api } from "../api/ipc";
import {
  action,
  conversationThread,
  copy,
  copyJwt,
  destroy,
  extractEmailAddr,
  forwardMail,
  isOutgoingMail,
  isStarred,
  mark,
  notify,
  open,
  openCompose,
  peerAddressOf,
  remove,
  s,
  selected as m,
  sendEmail,
  setReaderMode,
  toggleStar,
  visible,
} from "../stores/app";
import {
  avatarStyle,
  codeOf,
  formatBytes,
  keyedRows,
  keyOf,
  preview,
  safeLink,
  sender,
  senderInitial,
  sourceLabel,
} from "../mail-format";
import type { UnifiedMail } from "../types/mail";

const emit = defineEmits<{ shortcut: [event: KeyboardEvent] }>();

const forceLightPaper = ref(false);
const copiedField = ref("");
const quickText = ref("");
const quickInput = ref<HTMLTextAreaElement>();
const chatScroll = ref<HTMLElement>();
let copyTimer: ReturnType<typeof setTimeout> | undefined;

function focusQuickReply() {
  if (!m.value || m.value.source !== "cloud") return;
  void nextTick(() => {
    quickInput.value?.focus();
  });
}

defineExpose({ focusQuickReply });

function flashCopied(tag: string) {
  copiedField.value = tag;
  clearTimeout(copyTimer);
  copyTimer = setTimeout(() => {
    copiedField.value = "";
  }, 1500);
}

const peerAddress = computed(() => (m.value ? peerAddressOf(m.value) : ""));

const peerName = computed(() => {
  const cur = m.value;
  if (!cur) return "";
  const incoming = conversationThread.value.find((item) => item.direction === "in");
  if (incoming) return sender(incoming.mail);
  if (!isOutgoingMail(cur)) return sender(cur);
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
  conversationThread.value.some((item) => Boolean(item.mail.html)),
);

const totalPeerCount = computed(() => {
  const cur = m.value;
  if (!cur) return 0;
  if (s.readerMode === "chat") return conversationThread.value.length;
  const peer = peerAddressOf(cur);
  if (!peer) return 1;
  const keys = new Set<string>([keyOf(cur)]);
  for (const x of [...s.inboxPool, ...s.mails, ...s.sentPool]) {
    if (x.source !== cur.source) continue;
    if (cur.source === "temp" && x.tempAddress !== cur.tempAddress) continue;
    if (peerAddressOf(x) === peer) keys.add(keyOf(x));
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

function simpleTextOf(mail: UnifiedMail): string {
  if (mail.text.trim()) return mail.text.trim();
  if (!mail.html.trim()) return "";
  return mail.html
    .replace(/<br\s*\/?>/gi, "\n")
    .replace(/<\/(?:p|div|li)>/gi, "\n")
    .replace(/<[^>]*>/g, "")
    .replace(/&nbsp;/gi, " ")
    .replace(/&amp;/gi, "&")
    .replace(/&lt;/gi, "<")
    .replace(/&gt;/gi, ">")
    .replace(/&quot;/gi, '"')
    .replace(/&#39;/gi, "'")
    .replace(/\n{3,}/g, "\n\n")
    .trim();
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
    const emojiOnly = !rich && !meaningfulSubj && !atts.length && isEmojiOnly(plainText);
    const inlineMeta = !rich && !atts.length;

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

function scrollToTarget(behavior: ScrollBehavior = "auto") {
  void nextTick(() => {
    const container = chatScroll.value;
    if (!container) return;
    const curKey = m.value ? keyOf(m.value) : "";
    const lastKey = renderBubbles.value[renderBubbles.value.length - 1]?.key;
    if (!curKey || curKey === lastKey) {
      container.scrollTo({ top: container.scrollHeight, behavior });
      return;
    }
    const el = container.querySelector<HTMLElement>(
      `[data-bubble-key="${CSS.escape(curKey)}"]`,
    );
    if (el) {
      el.scrollIntoView({ block: "center", behavior });
    } else {
      container.scrollTo({ top: container.scrollHeight, behavior });
    }
  });
}

watch(
  () =>
    [
      m.value ? keyOf(m.value) : "",
      s.readerMode,
      conversationThread.value.length,
    ] as const,
  ([nextKey], prev) => {
    if (nextKey !== prev?.[0]) {
      forceLightPaper.value = false;
      copiedField.value = "";
    }
    scrollToTarget("auto");
  },
  { immediate: true },
);

function selectBubble(mail: UnifiedMail) {
  const k = keyOf(mail);
  if (visible.value.some((row) => keyOf(row) === k)) {
    s.selected = k;
  }
}

const replyAccount = computed(() => {
  const mail = m.value;
  if (!mail || mail.source !== "cloud") return null;
  if (mail.accountId !== null) {
    const found = s.accounts.find((a) => a.accountId === mail.accountId);
    if (found) return found;
  }
  const ownSet = new Map(s.accounts.map((a) => [a.email.toLowerCase(), a]));
  const rec = ownSet.get(extractEmailAddr(mail.recipient));
  if (rec) return rec;
  const snd = ownSet.get(extractEmailAddr(mail.senderAddress));
  if (snd) return snd;
  return s.accounts[0] ?? null;
});

const replyTarget = computed(() => {
  const mail = m.value;
  if (!mail || mail.source !== "cloud") return "";
  return peerAddress.value;
});

function replySubject(raw: string): string {
  const clean = raw.trim();
  if (!clean || clean === "无主题") return "Re: (无主题)";
  return /^re:/i.test(clean) ? clean : `Re: ${clean}`;
}

function resizeQuickInput() {
  const el = quickInput.value;
  if (!el) return;
  el.style.height = "auto";
  el.style.height = `${Math.min(116, Math.max(22, el.scrollHeight))}px`;
}

async function copyPeerAddr() {
  if (!peerAddress.value) return;
  await copy(peerAddress.value);
  flashCopied("peer");
}

async function copyMailBody(mail: UnifiedMail) {
  const text = (
    mail.text ||
    simpleTextOf(mail) ||
    preview(mail) ||
    mail.subject ||
    ""
  ).trim();
  if (!text) return;
  await copy(text);
  flashCopied(`body:${keyOf(mail)}`);
}

async function copyMailCode(mail: UnifiedMail, code: string) {
  if (!code) return;
  await copy(code);
  flashCopied(`code:${keyOf(mail)}`);
}

async function copyMailLink(mail: UnifiedMail, link: string) {
  if (!link) return;
  await copy(link);
  flashCopied(`link:${keyOf(mail)}`);
}

async function copyTempAddress(addr: string) {
  await copy(addr);
  flashCopied("tempAddr");
}

async function copyTempJwt(addr: string) {
  await copyJwt(addr);
  flashCopied("jwt");
}

async function download(key: string, name: string) {
  await action(async () => notify(`已保存至 ${await api.download(key, name)}`));
}

function expandToCompose() {
  const mail = m.value;
  if (!mail || mail.source !== "cloud") return;
  openCompose({
    accountId: replyAccount.value?.accountId ?? mail.accountId ?? null,
    sendType: "reply",
    replyEmailId: mail.id,
    to: replyTarget.value,
    subject: replySubject(mail.subject),
    text: quickText.value,
  });
}

async function submitQuickReply() {
  const mail = m.value;
  if (!mail || mail.source !== "cloud" || s.sending) return;
  const text = quickText.value.trim();
  if (!text) return;
  const account = replyAccount.value;
  if (!account) {
    notify("未找到对应的发件账号，请先刷新邮件列表", "error");
    return;
  }
  const target = replyTarget.value;
  if (!target) {
    expandToCompose();
    return;
  }
  const latestIn = [...conversationThread.value]
    .reverse()
    .find((x) => x.direction === "in")?.mail;
  const replyBase = latestIn ?? mail;
  const ok = await sendEmail({
    accountId: account.accountId,
    name: account.name?.trim() || "",
    sendType: "reply",
    replyEmailId: replyBase.id > 0 ? replyBase.id : null,
    to: [target],
    cc: [],
    bcc: [],
    subject: replySubject(replyBase.subject),
    text,
    attachments: [],
  });
  if (ok) {
    quickText.value = "";
    void nextTick(() => {
      resizeQuickInput();
      scrollToTarget("smooth");
    });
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
</script>
<template>
  <section class="reader">
    <div v-if="!m" key="empty" class="empty-state chat-stage mail-enter">
      <div class="empty-emblem">
        <Icon name="mail" :size="24" />
      </div>
      <h2>选择一封邮件开始对话</h2>
      <div class="shortcut-row" style="margin-top: 6px">
        <span><kbd>↑ / ↓</kbd> 切换</span>
        <span><kbd>Ctrl K</kbd> 搜索</span>
        <span v-if="s.cfg.cloudMail"><kbd>Ctrl N</kbd> 写信</span>
        <span><kbd>Alt M</kbd> 唤起</span>
      </div>
    </div>

    <div v-else class="reader-shell">
      <!-- Clean Sticky Telegram Contact Header -->
      <header class="chat-header">
        <div class="chat-peer">
          <span
            class="avatar avatar-chat"
            :style="avatarStyle(peerName, m.source === 'temp')"
          >
            {{ peerInitial }}
          </span>
          <div class="chat-peer-meta">
            <div class="chat-peer-top">
              <strong class="truncate">{{ peerName }}</strong>
              <span v-if="totalPeerCount > 1" class="chat-peer-count tabular">
                {{ totalPeerCount }}
              </span>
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
              <span v-if="headerChannelShort" class="chat-via">
                · {{ headerChannelShort }}
              </span>
            </div>
          </div>
        </div>

        <div class="chat-head-acts">
          <div
            v-if="totalPeerCount > 1"
            class="chat-mode-switch"
            role="tablist"
            aria-label="阅读视图"
          >
            <button
              type="button"
              class="chat-mode-btn"
              :class="{ active: s.readerMode === 'chat' }"
              @click="setReaderMode('chat')"
            >
              对话
            </button>
            <button
              type="button"
              class="chat-mode-btn"
              :class="{ active: s.readerMode === 'single' }"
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
            v-if="m.unread"
            type="button"
            class="icon-btn chat-head-btn"
            title="标为已读"
            aria-label="标为已读"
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
        </div>
      </header>

      <!-- Clean Silky Conversation Canvas -->
      <div class="chat-body-shell chat-stage">
        <div ref="chatScroll" class="chat-stream scroll">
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
                      :mail="b.mail"
                      :force-light="forceLightPaper"
                      :embedded="true"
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
                      <span v-if="b.mail.unread">未读</span>
                      <span>{{ b.clock }}</span>
                      <span v-if="b.direction === 'out'">✓✓</span>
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
                    class="bubble-meta"
                    :class="{ inline: b.inlineMeta }"
                  >
                    <Icon
                      v-if="isStarred(b.mail)"
                      name="star-filled"
                      :size="10.5"
                      class="star-indicator"
                    />
                    <span v-if="b.mail.unread" class="bubble-unread-tag">
                      未读
                    </span>
                    <time class="tabular">{{ b.clock }}</time>
                    <Icon
                      v-if="b.direction === 'out'"
                      name="check-double"
                      :size="12.5"
                      class="bubble-sent-tick"
                    />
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

        <!-- Temp Mailbox Footer OR Floating Unified Telegram Composer -->
        <footer v-if="m.tempAddress" class="tg-temp-footer reader-footer">
          <div class="row">
            <button type="button" @click="copyTempAddress(m.tempAddress)">
              <Icon
                :name="copiedField === 'tempAddr' ? 'check' : 'copy'"
                :size="14"
              />
              <span>
                {{ copiedField === "tempAddr" ? "已复制地址" : "复制临时地址" }}
              </span>
            </button>
            <button type="button" @click="copyTempJwt(m.tempAddress)">
              <Icon
                :name="copiedField === 'jwt' ? 'check' : 'key'"
                :size="14"
              />
              <span>
                {{ copiedField === "jwt" ? "已复制凭证" : "复制凭证 (JWT)" }}
              </span>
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

        <footer v-else class="tg-composer-wrap">
          <div class="tg-composer-dock">
            <EmojiPicker :disabled="s.sending" @select="insertQuickEmoji" />
            <textarea
              ref="quickInput"
              v-model="quickText"
              rows="1"
              class="tg-dock-input scroll"
              :disabled="s.sending"
              :placeholder="`发消息给 ${peerName}…`"
              @input="resizeQuickInput"
              @keydown="onQuickKeydown"
            />
            <span
              v-if="replyAccount"
              class="tg-dock-from truncate"
              :title="`当前使用 ${replyAccount.email} 回复，Ctrl+Enter 发送`"
            >
              {{ sourceLabel(m, isOutgoingMail(m)) }}
            </span>
            <button
              type="button"
              class="icon-btn tg-dock-btn"
              title="展开完整写信弹窗（支持抄送、密送与附件）"
              aria-label="完整写信"
              @click="expandToCompose"
            >
              <Icon name="expand" :size="14" />
            </button>
            <button
              type="button"
              class="primary tg-dock-send"
              :disabled="s.sending || !quickText.trim() || !replyAccount"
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
        </footer>
      </div>
    </div>
  </section>
</template>
