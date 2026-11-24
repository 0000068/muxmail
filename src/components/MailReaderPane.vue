<script setup lang="ts">
import { computed } from "vue";
import MessageBody from "./MessageBody.vue";
const emit = defineEmits<{ shortcut: [event: KeyboardEvent] }>();
import { api } from "../api/ipc";
import {
  action,
  copy,
  copyJwt,
  destroy,
  mark,
  notify,
  open,
  remove,
  s,
  selected as m,
} from "../stores/app";
import { codeOf, keyedRows, keyOf, safeLink, sender, senderInitial, timeOf } from "../mail-format";
const code = computed(() => (m.value ? codeOf(m.value) : ""));
const verificationLink = computed(() => (m.value ? safeLink(m.value.authLink, true) : ""));
const attachments = computed(() => keyedRows(m.value?.attachments ?? [], (a) =>
  a.key || JSON.stringify([a.filename, a.mimeType, a.size]),
));
async function download(key: string, name: string) {
  await action(async () => notify(`已保存至 ${await api.download(key, name)}`));
}
</script>
<template>
  <section class="reader">
    <div v-if="!m" class="empty">
      <div class="empty-mark">✉</div>
      <h2>选择一封邮件开始阅读</h2>
      <p>Ctrl K 搜索 · Ctrl R 刷新 · Ctrl 1 / 2 / 3 切换邮局</p>
    </div>
    <template v-else>
      <div class="reading scroll" :key="keyOf(m)">
        <header class="card">
          <small class="eyebrow">
            {{
              m.source === "cloud"
                ? s.cfg.cloudMail?.label || "主力邮局"
                : s.cfg.tempMail?.label || "临时邮箱"
            }}
          </small>
          <h2>{{ m.subject || "无主题" }}</h2>
          <div class="row">
            <span class="avatar">{{ senderInitial(m) }}</span>
            <div>
              <b>{{ sender(m) }}</b>
              <span v-if="m.senderAddress && m.senderAddress !== sender(m)" class="muted">&nbsp;&lt;{{ m.senderAddress }}&gt;</span>
              <br />
              <span class="pill">收件至：{{ m.recipient }}</span>
            </div>
          </div>
          <div class="row meta">
            <time>{{ timeOf(m, true) }}</time>
            <button v-if="m.unread" @click="mark(m)">标记已读</button>
            <button class="danger" @click="remove(m)">删除</button>
          </div>
        </header>
        <div v-if="code" class="banner highlight">
          🔑 验证码
          <strong class="mono">{{ code }}</strong>
          <button @click="copy(code)">一键复制</button>
        </div>
        <div v-if="verificationLink" class="banner highlight">
          ↗ 快捷验证链接
          <button @click="open(verificationLink)">在浏览器打开</button>
        </div>
        <MessageBody :mail="m" @shortcut="emit('shortcut', $event)" />
        <section v-if="m.attachments.length" class="card">
          <h3>附件 · {{ m.attachments.length }}</h3>
          <div
            class="attachment"
            v-for="{ row: a, key } in attachments"
            :key="key"
          >
            <b>📎 {{ a.filename }}</b>
            <small>{{ a.mimeType }} · {{ Math.ceil(a.size / 1024) }} KB</small>
            <button
              v-if="m.source === 'cloud' && a.key"
              @click="download(a.key, a.filename)"
            >
              保存至下载目录
            </button>
            <button
              v-else-if="m.source === 'temp' && s.cfg.tempMail"
              @click="open(s.cfg.tempMail!.url)"
            >
              临时附件请在原版网页查看下载 ↗
            </button>
          </div>
        </section>
      </div>
      <footer class="glass row" v-if="m.tempAddress">
        <button @click="copy(m.tempAddress)">复制临时地址</button>
        <button @click="copyJwt(m.tempAddress)">复制凭证 (JWT)</button>
        <button class="danger" @click="destroy(m.tempAddress)">
          销毁该临时邮箱
        </button>
      </footer>
      <footer class="glass" v-else>
        <small>
          主力邮件 · {{ m.recipient }}　快捷回复与撰写新邮件将在 Phase 3 上线
        </small>
      </footer>
    </template>
  </section>
</template>
