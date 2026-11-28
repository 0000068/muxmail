<script setup lang="ts">
import { computed, ref, watch } from "vue";
import MessageBody from "./MessageBody.vue";
import Icon from "./Icon.vue";
import { api } from "../api/ipc";
import {
  action,
  copy,
  copyJwt,
  destroy,
  makeBox,
  mark,
  notify,
  open,
  remove,
  s,
  selected as m,
} from "../stores/app";
import {
  avatarStyle,
  codeOf,
  formatBytes,
  keyedRows,
  keyOf,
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
const copiedField = ref<"" | "code" | "recipient" | "tempAddr" | "jwt">("");
let copyTimer: ReturnType<typeof setTimeout> | undefined;

watch(
  () => (m.value ? keyOf(m.value) : ""),
  () => {
    forceLightPaper.value = false;
    copiedField.value = "";
  },
);

function flashCopied(field: "code" | "recipient" | "tempAddr" | "jwt") {
  copiedField.value = field;
  clearTimeout(copyTimer);
  copyTimer = setTimeout(() => {
    copiedField.value = "";
  }, 1600);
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
</script>
<template>
  <section class="reader">
    <div v-if="!m" key="empty" class="empty-state mail-enter">
      <div class="empty-emblem">
        <Icon name="mail" :size="26" />
      </div>
      <h2>选择一封邮件开始阅读</h2>
      <div class="shortcut-row">
        <span><kbd>↑ / ↓</kbd> 切换</span>
        <span><kbd>Ctrl K</kbd> 搜索</span>
        <span><kbd>Ctrl R</kbd> 刷新</span>
        <span><kbd>Ctrl 1 / 2 / 3</kbd> 邮局</span>
      </div>
      <button
        v-if="s.cfg.tempMail?.enableUserCreateEmail"
        type="button"
        class="tonal"
        style="margin-top: 8px; height: 34px"
        :disabled="s.busy"
        @click="makeBox()"
      >
        <Icon name="bolt" :size="14" />
        <span>快速生成一个临时邮箱</span>
      </button>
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
                    <span>{{ forceLightPaper ? "暗色背景" : "原样白底" }}</span>
                  </button>
                  <button
                    v-if="m.unread"
                    type="button"
                    class="tonal"
                    @click="mark(m)"
                  >
                    <Icon name="check" :size="14" />
                    <span>标记已读</span>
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
                    <span
                      v-if="m.senderAddress && m.senderAddress !== sender(m)"
                      class="muted"
                    >
                      &lt;{{ m.senderAddress }}&gt;
                    </span>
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
              <button
                type="button"
                class="tonal"
                @click="open(verificationLink)"
              >
                <span>在浏览器打开</span>
                <Icon name="external" :size="13" />
              </button>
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

        <footer v-else class="glass-bar reader-footer">
          <span class="reader-footer-note">
            <Icon name="mail" :size="14" />
            <span>主力邮件 · {{ m.recipient || "收件箱" }}</span>
          </span>
          <small class="muted">快捷回复与撰写新邮件将在 Phase 3 上线</small>
        </footer>
      </div>
  </section>
</template>
