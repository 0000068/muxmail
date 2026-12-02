<script setup lang="ts">
import { computed, nextTick, onMounted, ref } from "vue";
import { formatBytes } from "../mail-format";
import {
  extractEmailAddr,
  filter,
  findSameDomainTempConflicts,
  minimizeCompose,
  notify,
  refreshSentHistory,
  requestCloseCompose,
  s,
  sendEmail,
} from "../stores/app";
import type { ComposeAttachmentDraft } from "../types/mail";
import EmojiPicker from "./EmojiPicker.vue";
import Icon from "./Icon.vue";
import SaltSelect, { type SelectOption } from "./SaltSelect.vue";

const MAX_FILES = 10;
const MAX_TOTAL_BYTES = 10 * 1024 * 1024;

const fileInput = ref<HTMLInputElement>();
const bodyInput = ref<HTMLTextAreaElement>();
const toInput = ref<HTMLInputElement>();
const showCc = ref(Boolean(s.compose?.cc));
const showBcc = ref(Boolean(s.compose?.bcc));
const formError = ref("");
const uncertainSend = ref(false);
const checkingSent = ref(false);
const sentCheckHint = ref("");
const sentCheckError = ref(false);
const submitStartedAt = ref(0);

const attachments = computed<ComposeAttachmentDraft[]>(
  () => s.compose?.attachments ?? [],
);

const accountOptions = computed<SelectOption[]>(() =>
  s.accounts.map((a) => ({
    value: String(a.accountId),
    label: a.email,
    meta: a.name?.trim() || undefined,
  })),
);

const selectedAccountId = computed({
  get: () => {
    const id = s.compose?.accountId ?? null;
    return id !== null ? String(id) : "";
  },
  set: (v: string) => {
    if (s.compose) s.compose.accountId = v ? Number(v) : null;
  },
});

const selectedAccount = computed(
  () =>
    s.accounts.find((a) => String(a.accountId) === selectedAccountId.value) ??
    null,
);

const totalAttBytes = computed(() =>
  attachments.value.reduce((sum, a) => sum + a.size, 0),
);

const sameDomainTempHits = computed(() => {
  if (!s.compose || !selectedAccount.value) return [];
  const allRecipients = [
    ...parseAddressList(s.compose.to),
    ...(showCc.value ? parseAddressList(s.compose.cc) : []),
    ...(showBcc.value ? parseAddressList(s.compose.bcc) : []),
  ];
  return findSameDomainTempConflicts(selectedAccount.value.email, allRecipients);
});

onMounted(() => {
  if (s.compose && !s.compose.attachments) {
    s.compose.attachments = [];
  }
  if (s.compose?.to) bodyInput.value?.focus();
  else toInput.value?.focus();
});

function parseAddressList(raw: string): string[] {
  return raw
    .split(/[,;，；\n\r]+/)
    .map((item) => item.trim())
    .filter(Boolean);
}

function readBase64(file: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => {
      const str = String(reader.result || "");
      const idx = str.indexOf(";base64,");
      resolve(idx >= 0 ? str.slice(idx + 8) : str);
    };
    reader.onerror = () => reject(new Error(`无法读取附件「${file.name}」`));
    reader.readAsDataURL(file);
  });
}

async function onPickFiles(e: Event) {
  if (!s.compose) return;
  if (!s.compose.attachments) s.compose.attachments = [];
  const input = e.target as HTMLInputElement;
  const picked = Array.from(input.files ?? []);
  input.value = "";
  if (!picked.length) return;

  formError.value = "";
  let runningBytes = totalAttBytes.value;
  for (const file of picked) {
    if (s.compose.attachments.length >= MAX_FILES) {
      formError.value = `单封邮件最多添加 ${MAX_FILES} 个附件`;
      break;
    }
    if (runningBytes + file.size > MAX_TOTAL_BYTES) {
      formError.value = "附件总大小不能超过 10 MB";
      break;
    }
    try {
      const contentBase64 = await readBase64(file);
      s.compose.attachments.push({
        filename: file.name,
        mimeType: file.type || "application/octet-stream",
        contentBase64,
        size: file.size,
      });
      s.compose.dirty = true;
      runningBytes += file.size;
    } catch (err) {
      notify(String(err), "error");
    }
  }
}

function removeAtt(index: number) {
  if (!s.compose?.attachments) return;
  s.compose.attachments.splice(index, 1);
  formError.value = "";
}

async function submit() {
  if (!s.compose || s.sending) return;
  formError.value = "";

  const account = selectedAccount.value;
  if (!account) {
    formError.value = s.accounts.length
      ? "请先明确选择要使用的发件账号"
      : "未找到可用的主力发件账号，请先刷新邮件列表";
    return;
  }
  const to = parseAddressList(s.compose.to);
  if (!to.length) {
    formError.value = "请至少填写一个收件人邮箱";
    toInput.value?.focus();
    return;
  }
  const cc = showCc.value ? parseAddressList(s.compose.cc) : [];
  const bcc = showBcc.value ? parseAddressList(s.compose.bcc) : [];
  const subject = s.compose.subject.trim();
  const text = s.compose.text;
  if (!subject && !text.trim() && !attachments.value.length) {
    formError.value = "请填写邮件主题或正文内容";
    bodyInput.value?.focus();
    return;
  }

  uncertainSend.value = false;
  sentCheckHint.value = "";
  sentCheckError.value = false;
  submitStartedAt.value = Date.now();
  const res = await sendEmail({
    accountId: account.accountId,
    name: account.name?.trim() || "",
    sendType: s.compose.sendType,
    replyEmailId:
      s.compose.sendType === "reply" ? s.compose.replyEmailId : null,
    to,
    cc,
    bcc,
    subject,
    text,
    attachments: attachments.value.map(
      ({ filename, mimeType, contentBase64 }) => ({
        filename,
        mimeType,
        contentBase64,
      }),
    ),
  });
  if (res.ok) {
    s.compose = null;
    s.composeMinimized = false;
  } else if (res.uncertain) {
    uncertainSend.value = true;
  }
}

async function checkSentMailbox() {
  if (checkingSent.value || !s.compose) return;
  checkingSent.value = true;
  sentCheckHint.value = "";
  sentCheckError.value = false;
  try {
    await refreshSentHistory(true, true);
    const wantedTo = parseAddressList(s.compose.to).map((x) =>
      extractEmailAddr(x),
    );
    const wantedSubj = s.compose.subject.trim().toLowerCase();
    const wantedAcc = selectedAccount.value;
    const minTs = submitStartedAt.value
      ? submitStartedAt.value - 90_000
      : Date.now() - 5 * 60_000;

    const candidates = s.sentPool.filter((m) => {
      if (m.timestampMs > 0 && m.timestampMs < minTs) return false;
      const sameAcc =
        !wantedAcc ||
        m.accountId === wantedAcc.accountId ||
        extractEmailAddr(m.senderAddress) === wantedAcc.email.toLowerCase();
      if (!sameAcc) return false;
      const rec = extractEmailAddr(m.recipient);
      const toMatch =
        !wantedTo.length || wantedTo.some((addr) => addr && rec.includes(addr));
      const subjMatch =
        !wantedSubj || (m.subject || "").trim().toLowerCase() === wantedSubj;
      return toMatch && subjMatch;
    });

    if (candidates.length) {
      const top = candidates[0];
      const hm = top.timestampMs
        ? new Date(top.timestampMs).toLocaleTimeString([], {
            hour: "2-digit",
            minute: "2-digit",
            hour12: false,
          })
        : "";
      sentCheckHint.value = `找到 ${candidates.length} 条匹配的「已发送」记录：${top.subject || "无主题"} → ${top.recipient}${hm ? `（${hm}）` : ""}，请勿重复发送。`;
    } else {
      sentCheckHint.value =
        "在「已发送」中暂未匹配到本次发件人、收件人与主题一致的记录，可先「最小化去已发送核对」后再决定是否重发。";
    }
  } catch (e) {
    sentCheckError.value = true;
    sentCheckHint.value = `核对「已发送」失败：${String(e)}（草稿已保留）`;
  } finally {
    checkingSent.value = false;
  }
}

function goToSentView() {
  // Preserve draft + attachments by minimizing compose instead of discarding s.compose!
  minimizeCompose();
  filter("cloud", null, "", 1);
}

function onBodyKeydown(e: KeyboardEvent) {
  if (e.ctrlKey && e.key === "Enter" && !e.isComposing) {
    e.preventDefault();
    void submit();
  }
}

function insertBodyEmoji(emoji: string) {
  if (!s.compose) return;
  const el = bodyInput.value;
  if (!el) {
    s.compose.text += emoji;
    s.compose.dirty = true;
    return;
  }
  const start = el.selectionStart ?? s.compose.text.length;
  const end = el.selectionEnd ?? start;
  s.compose.text =
    s.compose.text.slice(0, start) + emoji + s.compose.text.slice(end);
  s.compose.dirty = true;
  void nextTick(() => {
    el.focus();
    const pos = start + emoji.length;
    el.setSelectionRange(pos, pos);
  });
}
</script>

<template>
  <div v-if="s.compose" class="overlay" @click.self="requestCloseCompose">
    <section
      class="modal modal-compose"
      role="dialog"
      aria-modal="true"
      :aria-label="s.compose.sendType === 'reply' ? '回复邮件' : '撰写新邮件'"
    >
      <header class="modal-head">
        <h2>{{ s.compose.sendType === "reply" ? "回复邮件" : "撰写新邮件" }}</h2>
        <div class="row" style="gap: 2px">
          <button
            type="button"
            class="icon-btn"
            title="最小化草稿（保留内容去查看邮件）"
            aria-label="最小化草稿"
            @click="minimizeCompose"
          >
            <Icon name="minimize" :size="14" />
          </button>
          <button
            type="button"
            class="icon-btn"
            aria-label="关闭写信窗口"
            @click="requestCloseCompose"
          >
            <Icon name="close" :size="16" />
          </button>
        </div>
      </header>

      <div class="salt-group allow-overflow compose-fields">
        <div class="salt-form-row">
          <label class="salt-form-label">发件人</label>
          <SaltSelect
            v-if="accountOptions.length"
            v-model="selectedAccountId"
            :options="accountOptions"
            placeholder="请选择发件账号"
            aria-label="发件账号"
          />
          <span v-else class="muted" style="font-size: 13px">
            {{ s.cfg.cloudMail?.email || "暂无可用发件账号" }}
          </span>
        </div>

        <div class="salt-form-row">
          <label class="salt-form-label" for="compose-to">收件人</label>
          <div class="compose-to-wrap">
            <input
              id="compose-to"
              ref="toInput"
              v-model="s.compose.to"
              class="salt-row-input"
              placeholder="name@example.com（多个地址用逗号分隔）"
              autocomplete="off"
              @input="s.compose.dirty = true"
            />
            <div class="compose-cc-toggles">
              <button
                type="button"
                class="ghost compose-mini-btn"
                :class="{ active: showCc }"
                @click="showCc = !showCc"
              >
                抄送
              </button>
              <button
                type="button"
                class="ghost compose-mini-btn"
                :class="{ active: showBcc }"
                @click="showBcc = !showBcc"
              >
                密送
              </button>
            </div>
          </div>
        </div>

        <div v-if="showCc" class="salt-form-row">
          <label class="salt-form-label" for="compose-cc">抄送</label>
          <input
            id="compose-cc"
            v-model="s.compose.cc"
            class="salt-row-input"
            placeholder="抄送邮箱（选填，多个用逗号分隔）"
            autocomplete="off"
            @input="s.compose.dirty = true"
          />
        </div>

        <div v-if="showBcc" class="salt-form-row">
          <label class="salt-form-label" for="compose-bcc">密送</label>
          <input
            id="compose-bcc"
            v-model="s.compose.bcc"
            class="salt-row-input"
            placeholder="密送邮箱（选填，多个用逗号分隔）"
            autocomplete="off"
            @input="s.compose.dirty = true"
          />
        </div>

        <div class="salt-form-row">
          <label class="salt-form-label" for="compose-subject">主题</label>
          <input
            id="compose-subject"
            v-model="s.compose.subject"
            class="salt-row-input"
            placeholder="输入邮件主题"
            @input="s.compose.dirty = true"
          />
        </div>
      </div>

      <div
        v-if="sameDomainTempHits.length"
        class="inline-warn-banner"
        role="status"
      >
        <Icon name="alert" :size="14" />
        <span>
          {{ sameDomainTempHits.join("、") }} 与主力发件域名相同，会被主力邮局判为站内互发而退信；测试收信请改用「随机二级子域」临时邮箱或外部邮箱。
        </span>
      </div>

      <div
        v-if="s.compose.forwardedAttachmentNote"
        class="cache-banner"
        style="margin: 0"
      >
        <span class="row" style="gap: 6px">
          <Icon name="paperclip" :size="13" />
          <span>{{ s.compose.forwardedAttachmentNote }}</span>
        </span>
      </div>

      <div class="salt-card compose-editor">
        <textarea
          ref="bodyInput"
          v-model="s.compose.text"
          class="compose-textarea scroll"
          placeholder="输入邮件正文…（支持 Ctrl+Enter 快速发送）"
          @keydown="onBodyKeydown"
          @input="s.compose.dirty = true"
        />
      </div>

      <div v-if="attachments.length" class="compose-atts">
        <span
          v-for="(att, idx) in attachments"
          :key="`${att.filename}-${idx}`"
          class="att-chip"
        >
          <Icon name="paperclip" :size="12" />
          <span class="att-chip-name truncate">{{ att.filename }}</span>
          <small class="muted">{{ formatBytes(att.size) }}</small>
          <button
            type="button"
            class="att-chip-rm"
            aria-label="移除附件"
            @click="removeAtt(idx)"
          >
            <Icon name="close" :size="11" />
          </button>
        </span>
        <small class="muted compose-att-summary">
          {{ attachments.length }}/{{ MAX_FILES }} ·
          {{ formatBytes(totalAttBytes) }} / 10 MB
        </small>
      </div>

      <p v-if="formError" class="error" style="font-size: 12.5px">
        {{ formError }}
      </p>

      <div v-if="uncertainSend" class="uncertain-banner">
        <div class="uncertain-copy">
          <strong>发送结果待确认（草稿与附件已保留）</strong>
          <small :class="{ error: sentCheckError }">
            {{
              sentCheckHint ||
              "请求超时或网络中断，邮局可能已受理。建议先核对「已发送」，避免重复发出。"
            }}
          </small>
        </div>
        <div class="row" style="gap: 6px; flex: none">
          <button
            type="button"
            class="tonal"
            style="height: 28px; font-size: 12px"
            :disabled="checkingSent"
            @click="checkSentMailbox"
          >
            {{ checkingSent ? "核对中…" : "检查已发送" }}
          </button>
          <button
            type="button"
            class="ghost"
            style="height: 28px; font-size: 12px"
            @click="goToSentView"
          >
            最小化看已发送
          </button>
        </div>
      </div>

      <footer class="compose-foot">
        <div class="row">
          <input
            ref="fileInput"
            type="file"
            multiple
            hidden
            @change="onPickFiles"
          />
          <button
            type="button"
            :disabled="s.sending || attachments.length >= MAX_FILES"
            @click="fileInput?.click()"
          >
            <Icon name="paperclip" :size="14" />
            <span>添加附件</span>
          </button>
          <EmojiPicker :disabled="s.sending" @select="insertBodyEmoji" />
          <small class="muted">Ctrl + Enter 发送</small>
        </div>
        <div class="row">
          <button
            type="button"
            :disabled="s.sending"
            @click="requestCloseCompose"
          >
            取消
          </button>
          <button
            type="button"
            class="primary"
            :disabled="s.sending"
            @click="submit"
          >
            <Icon
              :name="s.sending ? 'refresh' : 'send'"
              :size="14"
              :class="{ spin: s.sending }"
            />
            <span>{{ s.sending ? "发送中…" : "发送邮件" }}</span>
          </button>
        </div>
      </footer>
    </section>
  </div>
</template>
