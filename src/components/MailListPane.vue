<script setup lang="ts">
import { computed, nextTick, ref } from "vue";
import {
  avatarStyle,
  codeOf,
  keyedRows,
  keyOf,
  preview,
  sender,
  senderInitial,
  sourceLabel,
  timeOf,
} from "../mail-format";
import {
  s,
  action,
  copy,
  mark,
  openSettings,
  prefs,
  refresh,
  remove,
  searchHistory,
  visible,
} from "../stores/app";
import Icon from "./Icon.vue";

const searchBox = ref<HTMLInputElement>();
const listRef = ref<HTMLElement>();
const copiedCodeKey = ref("");
const copiedTempHeader = ref(false);
let codeTimer: ReturnType<typeof setTimeout> | undefined;
let hdrTimer: ReturnType<typeof setTimeout> | undefined;

async function copyRowCode(m: (typeof visible.value)[number]) {
  const c = codeOf(m);
  if (!c) return;
  await copy(c);
  copiedCodeKey.value = keyOf(m);
  clearTimeout(codeTimer);
  codeTimer = setTimeout(() => {
    copiedCodeKey.value = "";
  }, 1500);
}

async function copyCurrentTemp() {
  if (!s.address) return;
  await copy(s.address);
  copiedTempHeader.value = true;
  clearTimeout(hdrTimer);
  hdrTimer = setTimeout(() => {
    copiedTempHeader.value = false;
  }, 1500);
}

const scopeTitle = computed(() => {
  if (s.filter === "all") return "全部收件箱";
  if (s.filter === "cloud") {
    if (s.kind === 1) return "已发送";
    if (s.account !== null) {
      const acc = s.accounts.find((a) => a.accountId === s.account);
      if (acc) return acc.email;
    }
    return s.cfg.cloudMail?.label || "主力邮局";
  }
  if (s.address) return s.address;
  return s.cfg.tempMail?.label || "临时邮箱";
});

const errorRows = computed(() =>
  keyedRows(s.errors, (e) => JSON.stringify([e.source, e.address, e.message])),
);

function scrollSelectedIntoView() {
  void nextTick(() => {
    listRef.value
      ?.querySelector<HTMLElement>(".mail-row.selected")
      ?.scrollIntoView({ block: "nearest", behavior: "smooth" });
  });
}

defineExpose({
  focusSearch: () => searchBox.value?.focus(),
  scrollSelectedIntoView,
});

const listWidth = ref<number>();
const width = computed(() => listWidth.value ?? s.cfg.listPaneWidth);
let start = 0,
  initial = 0;

function drag(e: PointerEvent) {
  if (e.button !== 0) return;
  (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  start = e.clientX;
  initial = width.value;
  listWidth.value = Math.round(initial);
}

function move(e: PointerEvent) {
  if (listWidth.value !== undefined) {
    listWidth.value = Math.round(
      Math.max(250, Math.min(440, initial + e.clientX - start)),
    );
  }
}

async function finish() {
  if (listWidth.value !== undefined) {
    const n = Math.round(listWidth.value);
    listWidth.value = undefined;
    await action(() => prefs({ listPaneWidth: n }));
  }
}
</script>
<template>
  <section class="list-pane" :style="{ width: width + 'px' }">
    <div class="list-controls">
      <div class="list-head-row">
        <div class="list-head-title-wrap">
          <h2 class="list-head-title truncate" :title="scopeTitle">
            {{ scopeTitle }}
          </h2>
          <span v-if="visible.length" class="list-head-count tabular">
            {{ visible.length }}
          </span>
        </div>
        <div class="row" style="gap: 4px; flex: none">
          <button
            v-if="s.filter === 'temp' && s.address"
            type="button"
            class="icon-btn"
            style="width: 28px; height: 28px"
            title="复制当前临时地址"
            aria-label="复制当前临时地址"
            @click="copyCurrentTemp"
          >
            <Icon :name="copiedTempHeader ? 'check' : 'copy'" :size="14" />
          </button>
          <button
            type="button"
            class="icon-btn"
            style="width: 28px; height: 28px"
            title="同步刷新邮件 (Ctrl+R)"
            aria-label="同步刷新邮件"
            :disabled="s.loading"
            @click="refresh()"
          >
            <Icon name="refresh" :size="14" :class="{ spin: s.loading }" />
          </button>
        </div>
      </div>

      <div class="search-well">
        <Icon name="search" :size="14" class="search-icon" />
        <input
          ref="searchBox"
          v-model="s.search"
          aria-label="搜索邮件"
          placeholder="搜索邮件、验证码"
          @keydown.enter="searchHistory"
        />
        <button
          v-if="s.search"
          type="button"
          class="icon-btn"
          style="width: 22px; height: 22px"
          aria-label="清空搜索"
          @click="s.search = ''"
        >
          <Icon name="close" :size="13" />
        </button>
        <button
          type="button"
          class="unread-filter-btn"
          :class="{ active: s.unreadOnly }"
          :title="s.unreadOnly ? '显示全部邮件 (U)' : '仅查看未读邮件 (U)'"
          :aria-pressed="s.unreadOnly"
          @click="s.unreadOnly = !s.unreadOnly"
        >
          未读
        </button>
      </div>
    </div>

    <div
      ref="listRef"
      class="messages scroll"
      aria-label="邮件列表"
      :aria-busy="s.loading"
    >
      <div v-if="s.usingCache" class="cache-banner">
        <span class="row" style="gap: 6px">
          <Icon name="cloud-off" :size="13" />
          <span>离线缓存</span>
        </span>
        <button type="button" :disabled="s.loading" @click="refresh()">
          重试
        </button>
      </div>

      <div
        v-for="{ row: e, key } in errorRows"
        :key="key"
        class="err-banner"
      >
        <span>
          {{ e.address || (e.source === "cloud" ? "主力邮局" : "临时邮箱") }} ·
          {{ e.message }}
        </span>
        <button type="button" @click="openSettings('connections')">
          去重连
        </button>
      </div>

      <template v-if="s.loading && !visible.length">
        <div v-for="n in 4" :key="n" class="skeleton-row" aria-hidden="true">
          <span class="skeleton-circle shimmer" />
          <span class="skeleton-lines">
            <span class="skeleton-bar shimmer" style="width: 52%" />
            <span class="skeleton-bar shimmer" style="width: 84%" />
            <span class="skeleton-bar shimmer" style="width: 66%" />
          </span>
        </div>
      </template>

      <div
        v-if="visible.length"
        :key="`${s.filter}-${s.kind}-${s.account ?? ''}-${s.address}`"
        class="messages-stack tab-pane-enter"
      >
        <div
          v-for="m in visible"
          :key="keyOf(m)"
          role="button"
          tabindex="0"
          class="mail-row"
          :class="{ selected: s.selected === keyOf(m), unread: m.unread }"
          @click="s.selected = keyOf(m)"
          @keydown.enter.prevent="s.selected = keyOf(m)"
          @keydown.space.prevent="s.selected = keyOf(m)"
        >
          <span
            class="avatar"
            :style="avatarStyle(sender(m), m.source === 'temp')"
          >
            {{ senderInitial(m) }}
            <span v-if="m.source === 'temp'" class="avatar-badge">
              <Icon name="bolt" :size="10" />
            </span>
          </span>
          <span class="mail-lines">
            <span class="mail-top">
              <span class="mail-sender">{{ sender(m) }}</span>
              <time class="mail-time tabular">{{ timeOf(m) }}</time>
            </span>
            <span class="mail-mid">
              <span class="mail-subject">{{ m.subject || "无主题" }}</span>
              <span class="mail-indicators">
                <button
                  v-if="codeOf(m)"
                  type="button"
                  class="otp-chip-inline mono"
                  :class="{ copied: copiedCodeKey === keyOf(m) }"
                  title="点击一键复制验证码"
                  @click.stop="copyRowCode(m)"
                >
                  <Icon
                    :name="copiedCodeKey === keyOf(m) ? 'check' : 'key'"
                    :size="10"
                  />
                  <span>{{
                    copiedCodeKey === keyOf(m) ? "已复制" : codeOf(m)
                  }}</span>
                </button>
                <i v-if="m.unread" class="unread-dot" />
              </span>
            </span>
            <span class="mail-bot">
              <span
                class="source-chip"
                :class="{ temp: m.source === 'temp' }"
              >
                {{ sourceLabel(m, s.kind === 1) }}
              </span>
              <span class="mail-preview">{{
                preview(m) || "（无正文预览）"
              }}</span>
            </span>
          </span>
          <span class="row-quick-actions" @click.stop>
            <button
              v-if="m.unread"
              type="button"
              class="quick-icon-btn"
              title="标记已读"
              aria-label="标记已读"
              @click="mark(m)"
            >
              <Icon name="check" :size="13" />
            </button>
            <button
              type="button"
              class="quick-icon-btn danger"
              title="删除邮件"
              aria-label="删除邮件"
              @click="remove(m)"
            >
              <Icon name="trash" :size="13" />
            </button>
          </span>
        </div>
      </div>

      <div v-if="!visible.length && !s.loading" class="list-empty">
        <Icon name="inbox" :size="24" />
        <span>
          {{
            s.unreadOnly
              ? "没有未读邮件"
              : s.search
                ? "没有匹配的邮件"
                : "暂无邮件"
          }}
        </span>
        <button
          v-if="s.unreadOnly || s.search"
          type="button"
          class="tonal"
          style="height: 28px; font-size: 12px"
          @click="
            s.unreadOnly = false;
            s.search = '';
          "
        >
          清除筛选
        </button>
      </div>

      <button
        v-if="s.more && s.filter !== 'temp'"
        type="button"
        :disabled="s.loading"
        class="load-more"
        @click="refresh(true)"
      >
        {{ s.loading ? "加载中…" : "加载更多历史邮件" }}
      </button>
    </div>

    <div
      class="resize-handle"
      :class="{ dragging: listWidth !== undefined }"
      role="separator"
      aria-label="调整列表宽度"
      @pointerdown="drag"
      @pointermove="move"
      @pointerup="finish"
      @pointercancel="listWidth = undefined"
    />
  </section>
</template>
