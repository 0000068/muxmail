<script setup lang="ts">
import { computed, ref } from "vue";
import { codeOf, keyedRows, keyOf, preview, sender, senderInitial, sourceLabel, timeOf } from "../mail-format";
import {
  s,
  action,
  copy,
  changeListScope,
  filter,
  makeBox,
  prefs,
  refresh,
  searchHistory,
  visible,
} from "../stores/app";
import type { Filter } from "../types/mail";
const options: [Filter, string][] = [
  ["all", "全部"],
  ["cloud", "主力"],
  ["temp", "临时"],
];
const searchBox = ref<HTMLInputElement>();
const errorRows = computed(() => keyedRows(s.errors, (e) =>
  JSON.stringify([e.source, e.address, e.message]),
));
defineExpose({ focusSearch: () => searchBox.value?.focus() });
const listWidth = ref<number>(),
  width = computed(() => listWidth.value ?? s.cfg.listPaneWidth);
let start = 0,
  initial = 0;
function drag(e: PointerEvent) {
  if (e.button !== 0) return;
  (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  start = e.clientX;
  initial = width.value;
  listWidth.value = initial;
}
function move(e: PointerEvent) {
  if (listWidth.value !== undefined)
    listWidth.value = Math.max(260, Math.min(460, initial + e.clientX - start));
}
async function finish() {
  if (listWidth.value !== undefined) {
    const n = listWidth.value;
    await action(() => prefs({ listPaneWidth: n }));
    listWidth.value = undefined;
  }
}
function tempDialog(mode: "create" | "import") {
  s.menu = false;
  s.boxDialog = mode;
}
function avatarColor(name: string) {
  let h = 0;
  for (const c of name) h = (h * 31 + c.charCodeAt(0)) % 360;
  return `hsl(${h} 26% 76%)`;
}
</script>
<template>
  <section class="list-pane" :style="{ width: width + 'px' }">
    <div class="list-controls">
      <div class="search">
        <span>⌕</span>
        <input
          ref="searchBox"
          v-model="s.search"
          aria-label="搜索邮件"
          placeholder="搜索邮件、地址、验证码"
          @keydown.enter="searchHistory"
        />
        <button v-if="s.search" @click="s.search = ''">×</button>
        <kbd v-else>Ctrl K</kbd>
      </div>
      <div class="segments">
        <button
          v-for="[f, label] in options"
          :key="f"
          :class="{ active: s.filter === f }"
          @click="filter(f)"
        >
          {{ label }}
        </button>
      </div>
      <div v-if="s.filter === 'cloud'" class="row">
        <select
          v-model="s.kind"
          aria-label="邮件类型"
          @change="changeListScope"
        >
          <option :value="0">收件箱</option>
          <option :value="1">已发</option>
        </select>
        <select
          v-model="s.account"
          aria-label="主力地址"
          @change="changeListScope"
        >
          <option :value="null">全部地址</option>
          <option v-for="a in s.accounts" :key="a.accountId" :value="a.accountId">
            {{ a.email }}
          </option>
        </select>
      </div>
      <div v-if="s.filter === 'temp'" class="row">
        <select v-model="s.address" aria-label="临时邮箱筛选">
          <option value="">所有临时邮箱</option>
          <option v-for="b in s.cfg.tempMail?.mailboxes" :key="b.address" :value="b.address">
            {{ b.address }}{{ b.invalid ? "（失效）" : "" }}
          </option>
        </select>
        <button v-if="s.address" @click="copy(s.address)">复制</button>
      </div>
    </div>
    <div class="messages scroll" aria-label="邮件列表" :aria-busy="s.loading">
      <div v-for="{ row: e, key } in errorRows" :key="key" class="banner">
        <small>
          {{ e.address || (e.source === "cloud" ? "主力邮局" : "临时邮箱") }} ·
          {{ e.message }}
        </small>
        <button @click="s.settings = true">去重连</button>
      </div>
      <button
        v-for="m in visible"
        :key="keyOf(m)"
        class="mail-row"
        :class="{ selected: s.selected === keyOf(m), unread: m.unread }"
        @click="s.selected = keyOf(m)"
      >
        <span
          class="avatar"
          :style="{
            background:
              m.source === 'temp' ? '#b5d5d9' : avatarColor(sender(m)),
          }"
        >
          {{ senderInitial(m) }}
          <sup v-if="m.source === 'temp'">ϟ</sup>
        </span>
        <span class="mail-lines">
          <span class="row spread">
            <b>{{ sender(m) }}</b>
            <time>{{ timeOf(m) }}</time>
          </span>
          <span class="subject">
            {{ m.subject || "无主题" }}
            <small v-if="codeOf(m)">🔑</small>
          </span>
          <span class="preview">
            <small>{{ sourceLabel(m, s.kind === 1) }}</small>
            {{ preview(m) }}
          </span>
        </span>
        <i v-if="m.unread" class="unread-dot" />
      </button>
      <p v-if="!visible.length" class="list-empty">
        {{
          s.loading ? "正在读取邮局…" : s.search ? "没有匹配的邮件" : "暂无邮件"
        }}
      </p>
      <button
        v-if="s.more && s.filter !== 'temp'"
        :disabled="s.loading"
        class="load-more"
        @click="refresh(true)"
      >
        加载更多历史邮件
      </button>
    </div>
    <footer class="glass row">
      <button
        class="primary"
        :disabled="s.busy || s.cfg.tempMail?.enableUserCreateEmail === false"
        @click="makeBox()"
      >
        ⚡ 一键临时邮箱
      </button>
      <button
        aria-label="更多临时邮箱操作"
        @click="s.cfg.tempMail ? (s.menu = !s.menu) : (s.settings = true)"
      >
        ▾
      </button>
      <button
        class="refresh"
        title="刷新 (Ctrl+R)"
        :disabled="s.loading"
        @click="refresh()"
      >
        <span :class="{ spin: s.loading }">⟳</span>
      </button>
      <div v-if="s.menu" class="pop">
        <button
          :disabled="!s.cfg.tempMail?.enableUserCreateEmail"
          @click="makeBox()"
        >
          普通临时邮箱
        </button>
        <button
          :disabled="
            !s.cfg.tempMail?.enableUserCreateEmail ||
            !s.cfg.tempMail?.randomSubdomainDomains.length
          "
          @click="makeBox(true)"
        >
          随机二级子域创建
        </button>
        <button
          :disabled="!s.cfg.tempMail?.enableUserCreateEmail"
          @click="tempDialog('create')"
        >
          自定义前缀 / 域名
        </button>
        <button @click="tempDialog('import')">粘贴凭证 (JWT) 导入</button>
      </div>
    </footer>
    <div
      class="resize"
      role="separator"
      aria-label="调整列表宽度"
      @pointerdown="drag"
      @pointermove="move"
      @pointerup="finish"
      @pointercancel="listWidth = undefined"
    />
  </section>
</template>
