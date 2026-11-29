<script setup lang="ts">
import { computed, nextTick, ref, watch } from "vue";
import MessageBody from "./MessageBody.vue";
import EmojiPicker from "./EmojiPicker.vue";
import Icon from "./Icon.vue";
import { api } from "../api/ipc";
import {
  action,
  copy,
  copyJwt,
  destroy,
  forwardMail,
  isStarred,
  mark,
  notify,
  open,
  openCompose,
  remove,
  s,
  selected as m,
  sendEmail,
  toggleStar,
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
  timeOf,
} from "../mail-format";

const emit = defineEmits<{ shortcut: [event: KeyboardEvent] }>();

const code = computed(() => (m.value ? codeOf(m.value) : ""));
const verificationLink = computed(() =>
  m.value ? safeLink(m.value.authLink, true) : "",
);
const attachments = computed(() =>
  keyedRows(
    m.value?.attachments ?? [],
    (a) => a.key || JSON.stringify([a.filename, a.mimeType, a.size]),
  ),
);

const forceLightPaper = ref(false);
const copiedField = ref<
  "" | "code" | "sender" | "recipient" | "tempAddr" | "jwt" | "body" | "link"
>("");
const quickText = ref("");
const quickInput = ref<HTMLTextAreaElement>();
let copyTimer: ReturnType<typeof setTimeout> | undefined;

function focusQuickReply() {
  if (!m.value || m.value.source !== "cloud") return;
  void nextTick(() => {
    quickInput.value?.focus();
  });
}

defineExpose({ focusQuickReply });

const replyAccount = computed(() => {
  const mail = m.value;
  if (!mail || mail.source !== "cloud") return null;
  return (
    s.accounts.find((a) => a.accountId === mail.accountId) ??
    s.accounts[0] ??
    null
  );
});

const replyTarget = computed(() => {
  const mail = m.value;
  if (!mail || mail.source !== "cloud") return "";
  if (s.kind === 1) {
    return (
      mail.recipient
        .split(/[,;]+/)
        .map((x) => x.trim())
        .find(Boolean) || mail.senderAddress
    );
  }
  return mail.senderAddress.trim();
});

function replySubject(raw: string): string {
  const clean = raw.trim();
  if (!clean) return "Re: (无主题)";
  return /^re:/i.test(clean) ? clean : `Re: ${clean}`;
}

function resizeQuickInput() {
  const el = quickInput.value;
  if (!el) return;
  el.style.height = "auto";
  el.style.height = `${Math.min(116, Math.max(34, el.scrollHeight))}px`;
}

watch(
  () => (m.value ? keyOf(m.value) : ""),
  () => {
    forceLightPaper.value = false;
    copiedField.value = "";
    quickText.value = "";
    void nextTick(resizeQuickInput);
  },
);

function flashCopied(
  field: "code" | "sender" | "recipient" | "tempAddr" | "jwt" | "body" | "link",
) {
  copiedField.value = field;
  clearTimeout(copyTimer);
  copyTimer = setTimeout(() => {
    copiedField.value = "";
  }, 1600);
}

async function copyBody() {
  const mail = m.value;
  if (!mail) return;
  const text = (mail.text || preview(mail) || mail.subject || "").trim();
  if (!text) return;
  await copy(text);
  flashCopied("body");
}

async function copyVerifyLink() {
  if (!verificationLink.value) return;
  await copy(verificationLink.value);
  flashCopied("link");
}

async function copySender(addr: string) {
  await copy(addr);
  flashCopied("sender");
}

async function copyCode() {
  if (!code.value) return;
  await copy(code.value);
  flashCopied("code");
}

async function copyRecipient(addr: string) {
  await copy(addr);
  flashCopied("recipient");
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
  const ok = await sendEmail({
    accountId: account.accountId,
    name: account.name?.trim() || "",
    sendType: "reply",
    replyEmailId: mail.id,
    to: [target],
    cc: [],
    bcc: [],
    subject: replySubject(mail.subject),
    text,
    attachments: [],
  });
  if (ok) {
    quickText.value = "";
    void nextTick(resizeQuickInput);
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
    <div v-if="!m" key="empty" class="empty-state mail-enter">
      <div class="empty-emblem">
        <Icon name="mail" :size="26" />
      </div>
      <h2>选择一封邮件开始阅读</h2>
      <div class="shortcut-row" style="margin-top: 6px">
        <span><kbd>↑ / ↓</kbd> 切换</span>
        <span><kbd>Ctrl K</kbd> 搜索</span>
        <span v-if="s.cfg.cloudMail"><kbd>Ctrl N</kbd> 写信</span>
        <span><kbd>Alt M</kbd> 唤起</span>
      </div>
    </div>

    <div v-else :key="keyOf(m)" class="reader-shell mail-enter">
      <div class="reading scroll">
        <div class="reading-inner">
          <header class="salt-card reader-head">
            <div class="reader-top-meta">
              <div class="row">
                <span
                  class="source-chip"
                  :class="{ temp: m.source === 'temp' }"
                >
                  {{
                    m.source === "cloud"
                      ? s.cfg.cloudMail?.label || "主力邮局"
                      : s.cfg.tempMail?.label || "临时邮箱"
                  }}
                </span>
                <time class="tabular">{{ timeOf(m, true) }}</time>
              </div>
              <div class="reader-actions">
                <button
                  type="button"
                  class="ghost star-btn"
                  :class="{ starred: isStarred(m) }"
                  :title="isStarred(m) ? '取消收藏 (S)' : '收藏邮件 (S)'"
                  :aria-label="isStarred(m) ? '取消收藏' : '收藏邮件'"
                  @click="toggleStar(m)"
                >
                  <Icon :name="isStarred(m) ? 'star-filled' : 'star'" :size="14" />
                </button>
                <button
                  v-if="m.source === 'cloud'"
                  type="button"
                  class="tonal"
                  title="快速回复 (R)"
                  @click="focusQuickReply"
                >
                  <Icon name="send" :size="13" />
                  <span>回复</span>
                </button>
                <button
                  v-if="m.source === 'cloud'"
                  type="button"
                  class="ghost"
                  title="转发此邮件"
                  @click="forwardMail(m)"
                >
                  <Icon name="forward" :size="14" />
                  <span>转发</span>
                </button>
                <button
                  type="button"
                  class="ghost"
                  title="复制邮件纯文本正文"
                  @click="copyBody"
                >
                  <Icon
                    :name="copiedField === 'body' ? 'check' : 'copy'"
                    :size="13"
                  />
                  <span>{{ copiedField === "body" ? "已复制" : "复制" }}</span>
                </button>
                <button
                  v-if="s.resolvedTheme === 'dark' && m.html"
                  type="button"
                  class="ghost"
                  :title="
                    forceLightPaper
                      ? '切换回暗色阅读背景'
                      : '切换为原样白纸背景'
                  "
                  @click="forceLightPaper = !forceLightPaper"
                >
                  <Icon :name="forceLightPaper ? 'moon' : 'sun'" :size="14" />
                  <span>{{ forceLightPaper ? "暗色" : "白底" }}</span>
                </button>
                <button
                  v-if="m.unread"
                  type="button"
                  class="ghost"
                  @click="mark(m)"
                >
                  <Icon name="check" :size="14" />
                  <span>已读</span>
                </button>
                <button
                  type="button"
                  class="danger-btn"
                  @click="remove(m)"
                >
                  <Icon name="trash" :size="14" />
                  <span>删除</span>
                </button>
              </div>
            </div>

            <h2 class="reader-subject">{{ m.subject || "无主题" }}</h2>

            <div class="reader-sender-bar">
              <span
                class="avatar avatar-sm"
                :style="avatarStyle(sender(m), m.source === 'temp')"
              >
                {{ senderInitial(m) }}
              </span>
              <div class="reader-sender-meta">
                <div class="reader-sender-line">
                  <b>{{ sender(m) }}</b>
                  <button
                    v-if="m.senderAddress && m.senderAddress !== sender(m)"
                    type="button"
                    class="sender-copy-btn"
                    :class="{ copied: copiedField === 'sender' }"
                    title="点击复制发件人地址"
                    @click="copySender(m.senderAddress)"
                  >
                    <span>&lt;{{ m.senderAddress }}&gt;</span>
                    <Icon
                      :name="copiedField === 'sender' ? 'check' : 'copy'"
                      :size="11"
                    />
                  </button>
                </div>
                <button
                  v-if="m.recipient"
                  type="button"
                  class="recipient-pill"
                  :class="{ copied: copiedField === 'recipient' }"
                  title="点击复制收件地址"
                  @click="copyRecipient(m.recipient)"
                >
                  <span>收件至：{{ m.recipient }}</span>
                  <Icon
                    :name="copiedField === 'recipient' ? 'check' : 'copy'"
                    :size="11"
                  />
                </button>
              </div>
            </div>
          </header>

          <div v-if="code" class="salt-card otp-bar">
            <div class="otp-left">
              <Icon name="key" :size="16" class="otp-glyph" />
              <span class="otp-label">验证码</span>
              <strong class="otp-value mono">{{ code }}</strong>
            </div>
            <button type="button" class="tonal" @click="copyCode">
              <Icon
                :name="copiedField === 'code' ? 'check' : 'copy'"
                :size="14"
              />
              <span>{{ copiedField === "code" ? "已复制" : "复制" }}</span>
            </button>
          </div>

          <div v-if="verificationLink" class="salt-card otp-bar">
            <div class="otp-left">
              <Icon name="external" :size="15" class="otp-glyph" />
              <span class="otp-label">验证链接</span>
              <small class="muted truncate" style="max-width: 420px">
                {{ verificationLink }}
              </small>
            </div>
            <div class="row" style="gap: 6px; flex: none">
              <button
                type="button"
                class="ghost"
                @click="copyVerifyLink"
              >
                <Icon
                  :name="copiedField === 'link' ? 'check' : 'copy'"
                  :size="13"
                />
                <span>{{ copiedField === "link" ? "已复制" : "复制" }}</span>
              </button>
              <button
                type="button"
                class="tonal"
                @click="open(verificationLink)"
              >
                <span>在浏览器打开</span>
                <Icon name="external" :size="13" />
              </button>
            </div>
          </div>

          <MessageBody
            :mail="m"
            :force-light="forceLightPaper"
            @shortcut="emit('shortcut', $event)"
          />

          <section v-if="m.attachments.length" class="salt-card att-card">
            <div class="att-head">
              <Icon name="paperclip" :size="14" />
              <span>附件 · {{ m.attachments.length }}</span>
            </div>
            <div
              v-for="{ row: a, key } in attachments"
              :key="key"
              class="att-row"
            >
              <div class="att-info">
                <b>{{ a.filename || "未命名附件" }}</b>
                <small class="muted">
                  {{ a.mimeType || "未知类型" }} · {{ formatBytes(a.size) }}
                </small>
              </div>
              <button
                v-if="m.source === 'cloud' && a.key"
                type="button"
                class="tonal"
                @click="download(a.key, a.filename)"
              >
                <Icon name="download" :size="14" />
                <span>下载</span>
              </button>
              <button
                v-else-if="m.source === 'temp' && s.cfg.tempMail"
                type="button"
                @click="open(s.cfg.tempMail!.url)"
              >
                <span>在原版网页查看</span>
                <Icon name="external" :size="13" />
              </button>
            </div>
          </section>
        </div>
      </div>

      <footer v-if="m.tempAddress" class="glass-bar reader-footer">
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

      <footer v-else class="glass-bar quick-reply-bar">
        <div class="quick-reply-meta">
          <span class="quick-reply-target truncate">
            <Icon name="send" :size="12" />
            <span>回复 {{ replyTarget || "收件人" }}</span>
            <span v-if="replyAccount" class="muted">
              · 使用 {{ replyAccount.email }}
            </span>
          </span>
          <button
            type="button"
            class="ghost quick-reply-expand"
            title="展开完整写信弹窗（支持抄送、密送与附件）"
            @click="expandToCompose"
          >
            <Icon name="expand" :size="12" />
            <span>完整写信</span>
          </button>
        </div>
        <div class="quick-reply-box">
          <EmojiPicker :disabled="s.sending" @select="insertQuickEmoji" />
          <textarea
            ref="quickInput"
            v-model="quickText"
            rows="1"
            class="quick-reply-input scroll"
            :disabled="s.sending"
            :placeholder="`快捷回复 ${replyTarget || ''}… (Ctrl+Enter 发送)`"
            @input="resizeQuickInput"
            @keydown="onQuickKeydown"
          />
          <button
            type="button"
            class="primary quick-reply-send"
            :disabled="s.sending || !quickText.trim() || !replyAccount"
            title="发送回复 (Ctrl+Enter)"
            @click="submitQuickReply"
          >
            <Icon
              :name="s.sending ? 'refresh' : 'send'"
              :size="14"
              :class="{ spin: s.sending }"
            />
            <span>{{ s.sending ? "发送中" : "发送" }}</span>
          </button>
        </div>
      </footer>
    </div>
  </section>
</template>
