<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import {
  codeOf,
  isSendDelayed,
  isSendFailed,
  keyedRows,
  keyOf,
  listPartyName,
  preview,
  sender,
  sendStatusLabel,
  sourceLabel,
  timeOf,
} from "../mail-format";
import {
  s,
  action,
  batchDelete,
  batchMarkRead,
  checkedMails,
  copy,
  copyJwt,
  destroy,
  dismissCacheWarning,
  exitBatchMode,
  forwardMail,
  isOutgoingMail,
  isStarred,
  mark,
  markAllVisibleRead,
  openCompose,
  openSettings,
  ownAddressOf,
  peerAddressOf,
  prefs,
  refresh,
  registerMenuDismisser,
  remove,
  searchHistory,
  selected as activeMail,
  selectMail,
  toggleBatchMode,
  toggleCheckAllVisible,
  toggleCheckMail,
  toggleStar,
  visible,
  visibleUnreadCount,
} from "../stores/app";
import type { UnifiedMail } from "../types/mail";
import Icon from "./Icon.vue";

const props = defineProps<{
  narrow?: boolean;
  inertChrome?: boolean;
}>();

const emit = defineEmits<{ quickReply: [] }>();

const searchBox = ref<HTMLInputElement>();
const listRef = ref<HTMLElement>();
const copiedCodeKey = ref("");
const copiedTempHeader = ref(false);
const ctxMail = ref<{ mail: UnifiedMail; x: number; y: number } | null>(null);
const tempHeadMenu = ref<{ x: number; y: number } | null>(null);
let codeTimer: ReturnType<typeof setTimeout> | undefined;
let hdrTimer: ReturnType<typeof setTimeout> | undefined;

async function copyRowCode(m: UnifiedMail) {
  const c = codeOf(m);
  if (!c) return;
  const ok = await copy(c, true);
  if (!ok) return;
  copiedCodeKey.value = keyOf(m);
  clearTimeout(codeTimer);
  codeTimer = setTimeout(() => {
    copiedCodeKey.value = "";
  }, 1500);
}

async function copyCurrentTemp() {
  if (!s.address) return;
  const ok = await copy(s.address);
  if (!ok) return;
  copiedTempHeader.value = true;
  clearTimeout(hdrTimer);
  hdrTimer = setTimeout(() => {
    copiedTempHeader.value = false;
  }, 1500);
}

function openTempHeaderMore(e: MouseEvent) {
  ctxMail.value = null;
  if (tempHeadMenu.value) {
    tempHeadMenu.value = null;
    return;
  }
  const rect = (e.currentTarget as HTMLElement).getBoundingClientRect();
  tempHeadMenu.value = {
    x: Math.max(8, Math.min(rect.right - 188, window.innerWidth - 208)),
    y: Math.min(rect.bottom + 6, window.innerHeight - 170),
  };
}

function clockHm(ms: number): string {
  if (!ms) return "";
  const d = new Date(ms);
  return `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
}

const lastSyncText = computed(() => {
  if (!s.lastSyncedAt) return "同步刷新邮件 (Ctrl+R)";
  return `上次同步 ${clockHm(s.lastSyncedAt)} · 点击刷新 (Ctrl+R)`;
});

const sourceHealthBanners = computed(() => {
  if (!s.initialSyncDone) return [];
  const items: {
    key: string;
    source: "cloud" | "temp";
    text: string;
    authExpired?: boolean;
  }[] = [];
  const hasCloudErrRow = s.errors.some((e) => e.source === "cloud");
  const hasTempErrRow = s.errors.some((e) => e.source === "temp");

  if (
    s.cfg.cloudMail &&
    s.syncStatus.cloudLastError &&
    !hasCloudErrRow &&
    s.filter !== "temp"
  ) {
    const okAt = clockHm(s.syncStatus.cloudLastOkMs);
    items.push({
      key: "cloud-sync-err",
      source: "cloud",
      authExpired: s.syncStatus.cloudMode === "auth_expired",
      text: `主力同步异常：${s.syncStatus.cloudLastError}${okAt ? ` · 上次成功于 ${okAt}` : ""}`,
    });
  }
  if (
    s.cfg.tempMail &&
    s.syncStatus.tempLastError &&
    !hasTempErrRow &&
    s.filter !== "cloud"
  ) {
    const okAt = clockHm(s.syncStatus.tempLastOkMs);
    items.push({
      key: "temp-sync-err",
      source: "temp",
      text: `临时同步异常：${s.syncStatus.tempLastError}${okAt ? ` · 上次成功于 ${okAt}` : ""}`,
    });
  }
  return items;
});

function hasRealSubject(m: UnifiedMail): boolean {
  const raw = (m.subject || "").trim();
  return Boolean(raw && raw !== "无主题" && raw !== "(无主题)");
}

function rowHeadline(m: UnifiedMail): string {
  if (hasRealSubject(m)) return m.subject.trim();
  return preview(m) || "（无主题）";
}

function rowSecondaryLine(m: UnifiedMail): string {
  const out = isOutgoingMail(m);
  if (hasRealSubject(m)) {
    return (
      preview(m) ||
      (out && isSendFailed(m) && m.sendError ? m.sendError : "") ||
      (m.attachments?.length ? `📎 ${m.attachments.length} 个附件` : "")
    );
  }
  if (out && isSendFailed(m) && m.sendError) return m.sendError;
  if (m.attachments?.length) return `📎 ${m.attachments.length} 个附件`;
  return "";
}

// If the currently active message in the reader is an outgoing reply (from sentPool)
// that isn't directly listed in the inbox view, mark the latest matching inbox row
// in that conversation so the list never loses visual orientation.
const fallbackActiveKey = computed(() => {
  const cur = activeMail.value;
  if (!cur || s.batchMode) return "";
  const curKey = keyOf(cur);
  if (visible.value.some((x) => keyOf(x) === curKey)) return "";
  if (!isOutgoingMail(cur)) return "";
  const peer = peerAddressOf(cur);
  const own = ownAddressOf(cur);
  if (!peer || !own) return "";
  const match = visible.value.find(
    (x) =>
      x.source === cur.source &&
      peerAddressOf(x) === peer &&
      ownAddressOf(x) === own,
  );
  return match ? keyOf(match) : "";
});

const allVisibleChecked = computed(
  () =>
    visible.value.length > 0 &&
    visible.value.every((m) => s.checkedKeys.includes(keyOf(m))),
);

const checkedUnreadCount = computed(
  () => checkedMails.value.filter((m) => m.unread).length,
);

const scopeTitle = computed(() => {
  if (s.filter === "all") return "全部收件箱";
  if (s.filter === "starred") return "收藏夹";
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

const scopeSubtitle = computed(() => {
  const total = visible.value.length;
  if (s.loading && !total) return "正在同步…";
  if (!total) return s.unreadOnly ? "无未读" : "暂无邮件";
  const unread = visibleUnreadCount.value;
  if (s.unreadOnly) return `${total} 封未读`;
  return unread > 0 ? `${total} 封 · ${unread} 未读` : `${total} 封邮件`;
});

const errorRows = computed(() =>
  keyedRows(s.errors, (e) => JSON.stringify([e.source, e.address, e.message])),
);

function onRowClick(e: MouseEvent, m: UnifiedMail) {
  const k = keyOf(m);
  if (s.batchMode || e.ctrlKey || e.metaKey || e.shiftKey) {
    toggleCheckMail(k, e.shiftKey);
    return;
  }
  selectMail(m);
}

function openMailContext(e: MouseEvent, mail: UnifiedMail) {
  tempHeadMenu.value = null;
  const x = Math.min(e.clientX, window.innerWidth - 216);
  const y = Math.min(e.clientY, window.innerHeight - 288);
  ctxMail.value = { mail, x, y };
}

function openRowMore(e: MouseEvent, mail: UnifiedMail) {
  tempHeadMenu.value = null;
  const rect = (e.currentTarget as HTMLElement).getBoundingClientRect();
  const x = Math.max(8, Math.min(rect.right - 196, window.innerWidth - 216));
  const y = Math.min(rect.bottom + 4, window.innerHeight - 288);
  ctxMail.value = { mail, x, y };
}

function ctxReply(mail: UnifiedMail) {
  ctxMail.value = null;
  selectMail(mail);
  void nextTick(() => emit("quickReply"));
}

function ctxForward(mail: UnifiedMail) {
  ctxMail.value = null;
  forwardMail(mail);
}

function onDocDown(e: MouseEvent) {
  const target = e.target as HTMLElement | null;
  if (ctxMail.value && !target?.closest?.(".ctx-menu")) {
    ctxMail.value = null;
  }
  if (tempHeadMenu.value && !target?.closest?.(".ctx-menu")) {
    tempHeadMenu.value = null;
  }
}

const winW = ref(typeof window !== "undefined" ? window.innerWidth : 1200);
function onWinResize() {
  winW.value = window.innerWidth;
}

let stopMenuDismiss: (() => void) | undefined;

onMounted(() => {
  document.addEventListener("mousedown", onDocDown);
  window.addEventListener("resize", onWinResize);
  stopMenuDismiss = registerMenuDismisser(() => {
    const had = Boolean(ctxMail.value || tempHeadMenu.value);
    ctxMail.value = null;
    tempHeadMenu.value = null;
    return had;
  });
});
onBeforeUnmount(() => {
  stopMenuDismiss?.();
  document.removeEventListener("mousedown", onDocDown);
  window.removeEventListener("resize", onWinResize);
});

function onSearchFocus() {
  if (winW.value < 980) s.sidebarOpen = false;
}

function focusRow(row: HTMLElement | null | undefined) {
  if (!row) return;
  row.focus({ preventScroll: true });
  row.scrollIntoView({ block: "nearest" });
}

function scrollSelectedIntoView() {
  void nextTick(() =>
    focusRow(listRef.value?.querySelector<HTMLElement>(".mail-row.selected")),
  );
}

// Moving the batch cursor must not open the message or start its read timer.
function moveBatchFocus(delta: 1 | -1) {
  const rows = listRef.value?.querySelectorAll<HTMLElement>(".mail-row");
  if (!rows?.length) return;
  const current = Array.from(rows).findIndex((row) => row.contains(document.activeElement));
  const start = delta === 1 ? 0 : rows.length - 1;
  const index = current < 0 ? start : Math.max(0, Math.min(rows.length - 1, current + delta));
  focusRow(rows[index]);
}

function onSearchKeydown(e: KeyboardEvent) {
  if (e.isComposing || e.altKey || e.metaKey || e.ctrlKey || e.shiftKey) return;
  if (e.key === "Enter") {
    e.preventDefault();
    searchHistory();
    return;
  }
  if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
  if (!visible.value.length) return;
  e.preventDefault();
  const down = e.key === "ArrowDown";
  if (s.batchMode) {
    moveBatchFocus(down ? 1 : -1);
    return;
  }
  selectMail(visible.value[down ? 0 : visible.value.length - 1]);
  scrollSelectedIntoView();
}

watch(
  () => [s.filter, s.kind, s.account, s.address, s.search, s.unreadOnly, s.sortAsc],
  () => {
    if (listRef.value) listRef.value.scrollTop = 0;
  },
  { flush: "post" },
);

defineExpose({
  focusSearch: () => {
    searchBox.value?.focus();
    searchBox.value?.select();
  },
  scrollSelectedIntoView,
  moveBatchFocus,
});

const listWidth = ref<number>();
const rawWidth = computed(() => listWidth.value ?? s.cfg.listPaneWidth);
// Dynamically clamp effective list width on narrow viewports so the reader pane ALWAYS
// retains >= 380px even if the user saved a wide 440px list width on a larger monitor.
const width = computed(() => {
  const maxForViewport =
    winW.value < 980
      ? Math.max(250, Math.min(340, winW.value - 380))
      : Math.min(440, winW.value - (s.sidebarOpen ? 216 : 0) - 380);
  return Math.min(rawWidth.value, maxForViewport);
});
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
    <!-- Unified 52px macOS Mail List Toolbar -->
    <header class="list-topbar" data-tauri-drag-region>
      <div
        v-if="!s.sidebarOpen || props.narrow"
        class="list-leading-acts"
        :inert="props.inertChrome"
      >
        <button
          type="button"
          class="mac-tb-btn titlebar-menu"
          :aria-expanded="s.sidebarOpen"
          :title="s.sidebarOpen ? '收起导航栏' : '展开导航栏'"
          :aria-label="s.sidebarOpen ? '收起导航栏' : '展开导航栏'"
          @click="s.sidebarOpen = !s.sidebarOpen"
        >
          <Icon name="sidebar" :size="16" />
        </button>
        <button
          v-if="s.cfg.cloudMail"
          type="button"
          class="mac-tb-btn"
          title="撰写新邮件 (Ctrl+N)"
          aria-label="撰写新邮件"
          @click="openCompose()"
        >
          <Icon name="edit" :size="16" />
        </button>
      </div>

      <div class="list-title-block" data-tauri-drag-region>
        <h2 class="list-head-title truncate" :title="scopeTitle">
          {{ scopeTitle }}
        </h2>
        <span class="list-head-sub tabular truncate">
          {{ scopeSubtitle }}
        </span>
      </div>

      <div class="list-topbar-acts" :inert="props.inertChrome">
        <template v-if="s.filter === 'temp' && s.address">
          <button
            type="button"
            class="mac-tb-btn"
            title="复制当前临时地址"
            aria-label="复制当前临时地址"
            @click="copyCurrentTemp"
          >
            <Icon :name="copiedTempHeader ? 'check' : 'copy'" :size="14" />
          </button>
          <button
            type="button"
            class="mac-tb-btn"
            title="更多操作（凭证 / 移除 / 销毁）"
            aria-label="临时邮箱更多操作"
            @click="openTempHeaderMore"
          >
            <Icon name="more" :size="14" />
          </button>
        </template>

        <button
          type="button"
          class="mac-tb-btn filter-btn"
          :class="{ active: s.unreadOnly }"
          :aria-pressed="s.unreadOnly"
          :title="s.unreadOnly ? '取消未读筛选 (U)' : '仅查看未读邮件 (U)'"
          aria-label="仅查看未读邮件"
          @click="s.unreadOnly = !s.unreadOnly"
        >
          <Icon :name="s.unreadOnly ? 'filter-filled' : 'filter'" :size="15" />
        </button>

        <button
          type="button"
          class="mac-tb-btn sort-toggle-btn"
          :class="{ active: s.sortAsc }"
          :aria-pressed="s.sortAsc"
          :title="
            s.sortAsc
              ? '当前：最早优先（点击切最新优先）'
              : '当前：最新优先（点击切最早优先）'
          "
          aria-label="切换排序顺序"
          @click="s.sortAsc = !s.sortAsc"
        >
          <Icon :name="s.sortAsc ? 'sort-asc' : 'sort-desc'" :size="15" />
        </button>

        <button
          v-if="visibleUnreadCount > 0 && !s.batchMode"
          type="button"
          class="mac-tb-btn"
          :disabled="s.batchBusy"
          :title="`将当前列表 ${visibleUnreadCount} 封未读全部标为已读`"
          aria-label="全部标为已读"
          @click="markAllVisibleRead"
        >
          <Icon name="check-double" :size="15" />
        </button>

        <button
          v-if="visible.length > 0 || s.batchMode"
          type="button"
          class="mac-tb-btn"
          :class="{ active: s.batchMode }"
          :title="
            s.batchMode
              ? '退出批量管理 (Esc)'
              : '批量管理邮件（支持 Ctrl/Shift 多选）'
          "
          aria-label="批量管理"
          :aria-pressed="s.batchMode"
          @click="toggleBatchMode"
        >
          <Icon name="check-square" :size="14" />
        </button>

        <button
          type="button"
          class="mac-tb-btn"
          :title="lastSyncText"
          aria-label="同步刷新邮件"
          :disabled="s.loading"
          @click="refresh()"
        >
          <Icon name="refresh" :size="14" :class="{ spin: s.loading }" />
        </button>
      </div>
    </header>

    <!-- Teleported macOS Toolbar Search Field inside Unified Reader Toolbar -->
    <Teleport defer to="#mail-search">
      <div
        class="search-well"
        @click.self="searchBox?.focus()"
      >
        <Icon name="search" :size="14" />
        <input
          ref="searchBox"
          v-model="s.search"
          aria-label="搜索邮件"
          aria-keyshortcuts="Control+k"
          placeholder="搜索"
          @focus="onSearchFocus"
          title="回车搜索历史邮件，↓ 定位首条结果，↑ 定位末条结果"
          @keydown="onSearchKeydown"
        />
        <button
          v-if="s.search"
          type="button"
          class="clear-search"
          aria-label="清空搜索"
          @click="
            s.search = '';
            searchBox?.focus();
          "
        >
          <Icon name="close" :size="11" />
        </button>
        <kbd v-else aria-hidden="true">Ctrl K</kbd>
      </div>
    </Teleport>

    <!-- Contextual Apple Mail Filter / Batch Strips (only appear when active) -->
    <div v-if="s.unreadOnly || s.sortAsc || s.batchMode" class="list-subbars">
      <div v-if="(s.unreadOnly || s.sortAsc) && !s.batchMode" class="list-filter-strip">
        <span class="list-filter-label">
          <Icon name="filter" :size="12" />
          <span>
            {{
              s.unreadOnly && s.sortAsc
                ? "已筛选：未读 · 最早优先"
                : s.unreadOnly
                  ? "已筛选：仅未读邮件"
                  : "排序：最早优先"
            }}
          </span>
        </span>
        <button
          type="button"
          class="ghost list-filter-clear"
          @click="
            s.unreadOnly = false;
            s.sortAsc = false;
          "
        >
          重置
        </button>
      </div>

      <div
        v-if="s.batchMode"
        class="batch-bar tab-pane-enter"
        role="toolbar"
        aria-label="批量操作栏"
      >
        <button
          type="button"
          class="ghost batch-sel-btn"
          @click="toggleCheckAllVisible"
        >
          <span class="salt-checkbox sm" :class="{ on: allVisibleChecked }">
            <Icon v-if="allVisibleChecked" name="check" :size="10" />
          </span>
          <span>{{ allVisibleChecked ? "取消" : "全选" }}</span>
          <span class="batch-num tabular">{{ checkedMails.length }}</span>
        </button>

        <div class="row" style="gap: 4px">
          <button
            type="button"
            class="tonal batch-act-btn"
            :disabled="s.batchBusy || checkedUnreadCount === 0"
            title="将选中邮件标为已读"
            @click="batchMarkRead()"
          >
            <Icon name="check" :size="12" />
            <span>已读</span>
          </button>
          <button
            type="button"
            class="danger-btn batch-act-btn"
            :disabled="s.batchBusy || checkedMails.length === 0"
            title="批量删除选中邮件"
            @click="batchDelete"
          >
            <Icon name="trash" :size="12" />
            <span>删除</span>
          </button>
          <button
            type="button"
            class="mac-tb-btn"
            style="width: 24px; height: 24px"
            title="退出批量管理 (Esc)"
            aria-label="退出批量管理"
            @click="exitBatchMode"
          >
            <Icon name="close" :size="12" />
          </button>
        </div>
      </div>
    </div>

    <div
      ref="listRef"
      class="messages scroll"
      aria-label="邮件列表"
      :aria-busy="s.loading"
    >
      <div v-if="s.cacheWarning" class="cache-banner" role="status">
        <span class="row" style="gap: 6px; min-width: 0">
          <Icon name="alert" :size="13" />
          <span class="truncate" :title="s.cacheWarning">
            离线缓存写入失败：{{ s.cacheWarning }}
          </span>
        </span>
        <button type="button" @click="dismissCacheWarning">知道了</button>
      </div>

      <div v-if="s.usingCache" class="cache-banner">
        <span class="row" style="gap: 6px">
          <Icon
            :name="!s.initialSyncDone ? 'refresh' : 'cloud-off'"
            :size="13"
            :class="{ spin: !s.initialSyncDone }"
          />
          <span>
            {{
              !s.initialSyncDone
                ? "正在连接邮局，先显示本地缓存"
                : "网络异常，当前显示本地缓存"
            }}
          </span>
        </span>
        <button
          v-if="s.initialSyncDone"
          type="button"
          :disabled="s.loading"
          @click="refresh()"
        >
          重试
        </button>
      </div>

      <div
        v-else-if="
          s.initialSyncDone &&
          s.loading &&
          (s.loadingCloud !== s.loadingTemp)
        "
        class="cache-banner"
      >
        <span class="row" style="gap: 6px">
          <Icon name="refresh" :size="13" class="spin" />
          <span>
            {{
              s.loadingCloud
                ? "临时邮箱已加载，正在同步主力邮局…"
                : "主力邮局已加载，正在同步临时邮箱…"
            }}
          </span>
        </span>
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
        <div class="row" style="gap: 4px; flex: none">
          <button
            type="button"
            :disabled="s.loading"
            @click="refresh(false, e.source)"
          >
            重试
          </button>
          <button type="button" @click="openSettings('connections')">
            设置
          </button>
        </div>
      </div>

      <div
        v-for="item in sourceHealthBanners"
        :key="item.key"
        class="err-banner"
      >
        <span>{{ item.text }}</span>
        <button
          v-if="item.authExpired"
          type="button"
          @click="openSettings('connections')"
        >
          去重连
        </button>
        <button
          v-else
          type="button"
          :disabled="s.loading"
          @click="refresh(false, item.source)"
        >
          重试
        </button>
      </div>

      <template v-if="s.loading && !visible.length">
        <div v-for="n in 4" :key="n" class="skeleton-row" aria-hidden="true">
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
          :aria-pressed="s.batchMode ? s.checkedKeys.includes(keyOf(m)) : undefined"
          :aria-current="!s.batchMode && s.selected === keyOf(m) ? 'true' : undefined"
          tabindex="0"
          class="mail-row"
          :class="{
            selected: !s.batchMode && s.selected === keyOf(m),
            'thread-active':
              !s.batchMode &&
              s.selected !== keyOf(m) &&
              fallbackActiveKey === keyOf(m),
            checked: s.batchMode && s.checkedKeys.includes(keyOf(m)),
            unread: m.unread,
            'has-otp': Boolean(codeOf(m)),
          }"
          @click="onRowClick($event, m)"
          @contextmenu.prevent="openMailContext($event, m)"
          @keydown.enter.self.prevent="
            s.batchMode ? toggleCheckMail(keyOf(m)) : selectMail(m)
          "
          @keydown.space.self.prevent="
            s.batchMode ? toggleCheckMail(keyOf(m)) : selectMail(m)
          "
        >
          <span v-if="s.batchMode" class="batch-check-slot" aria-hidden="true">
            <span
              class="salt-checkbox"
              :class="{ on: s.checkedKeys.includes(keyOf(m)) }"
            >
              <Icon
                v-if="s.checkedKeys.includes(keyOf(m))"
                name="check"
                :size="12"
              />
            </span>
          </span>
          <i v-else-if="m.unread" class="unread-dot" aria-label="未读" />

          <span class="mail-lines">
            <span class="mail-top">
              <span
                class="mail-sender"
                :title="listPartyName(m, isOutgoingMail(m))"
              >
                {{ listPartyName(m, isOutgoingMail(m)) }}
              </span>
              <time class="mail-time tabular" :title="timeOf(m, true)">
                {{ timeOf(m) }}
              </time>
            </span>

            <span class="mail-mid">
              <span
                class="mail-subject"
                :class="{ 'as-preview': !hasRealSubject(m) }"
              >
                {{ rowHeadline(m) }}
              </span>
              <span class="mail-indicators">
                <span
                  v-if="isOutgoingMail(m) && isSendFailed(m)"
                  class="send-status-chip failed"
                  :title="m.sendError || sendStatusLabel(m)"
                >
                  {{ sendStatusLabel(m) }}
                </span>
                <span
                  v-else-if="isOutgoingMail(m) && isSendDelayed(m)"
                  class="send-status-chip delayed"
                  :title="m.sendError || '投递延迟'"
                >
                  延迟
                </span>
                <button
                  v-if="codeOf(m)"
                  type="button"
                  class="otp-chip-inline mono"
                  :class="{ copied: copiedCodeKey === keyOf(m) }"
                  title="点击安全复制验证码"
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
                <Icon
                  v-if="isStarred(m)"
                  name="star-filled"
                  :size="11"
                  class="star-indicator"
                />
              </span>
            </span>

            <span class="mail-bot">
              <span
                v-if="m.source === 'temp' || s.accounts.length !== 1"
                class="source-chip"
                :class="{ temp: m.source === 'temp' }"
              >
                {{ sourceLabel(m, isOutgoingMail(m)) }}
              </span>
              <span v-if="rowSecondaryLine(m)" class="mail-preview">
                {{ rowSecondaryLine(m) }}
              </span>
            </span>
          </span>

          <!-- Non-OTP rows get full inline quick actions on top-right; OTP rows get a compact top-right '...' button so the line-2 OTP chip NEVER moves or hides! -->
          <span
            v-if="!s.batchMode && !codeOf(m)"
            class="row-quick-actions"
            @click.stop
          >
            <button
              type="button"
              class="quick-icon-btn"
              :class="{ starred: isStarred(m) }"
              :title="isStarred(m) ? '取消收藏 (S)' : '收藏邮件 (S)'"
              :aria-label="isStarred(m) ? '取消收藏' : '收藏邮件'"
              @click="toggleStar(m)"
            >
              <Icon
                :name="isStarred(m) ? 'star-filled' : 'star'"
                :size="13"
              />
            </button>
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

          <span
            v-else-if="!s.batchMode && codeOf(m)"
            class="row-otp-more"
            @click.stop
          >
            <button
              type="button"
              class="quick-icon-btn"
              title="更多操作（收藏 / 已读 / 删除）"
              aria-label="更多操作"
              @click="openRowMore($event, m)"
            >
              <Icon name="more" :size="13" />
            </button>
          </span>
        </div>
      </div>

      <div v-if="!visible.length && !s.loading" class="list-empty">
        <Icon name="inbox" :size="24" />
        <span>
          {{
            s.filter === "starred" && !s.search && !s.unreadOnly
              ? "暂无收藏邮件"
              : s.search
                ? (s.unreadOnly ? "没有匹配的未读邮件" : "没有匹配的邮件")
                : s.unreadOnly
                  ? "没有未读邮件"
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
        v-if="s.more && s.filter !== 'temp' && s.filter !== 'starred'"
        type="button"
        :disabled="s.loading"
        class="load-more"
        @click="refresh(true)"
      >
        {{ s.loading ? "加载中…" : "加载更多历史邮件" }}
      </button>
    </div>

    <Teleport to="body">
      <Transition name="pop">
        <div
          v-if="tempHeadMenu && s.address"
          class="ctx-menu"
          :style="{ left: tempHeadMenu.x + 'px', top: tempHeadMenu.y + 'px' }"
          role="menu"
        >
          <button
            type="button"
            class="pop-menu-item"
            @click="
              copyJwt(s.address);
              tempHeadMenu = null;
            "
          >
            <Icon name="key" :size="14" />
            <span>安全复制凭证 (JWT)</span>
          </button>
          <span class="menu-sep" />
          <button
            type="button"
            class="pop-menu-item"
            @click="
              destroy(s.address, true);
              tempHeadMenu = null;
            "
          >
            <Icon name="close" :size="14" />
            <span>仅从本机移除</span>
          </button>
          <button
            type="button"
            class="pop-menu-item danger"
            @click="
              destroy(s.address, false);
              tempHeadMenu = null;
            "
          >
            <Icon name="trash" :size="14" />
            <span>销毁此临时邮箱</span>
          </button>
        </div>
      </Transition>
    </Teleport>

    <Teleport to="body">
      <Transition name="pop">
        <div
          v-if="ctxMail"
          class="ctx-menu"
          :style="{ left: ctxMail.x + 'px', top: ctxMail.y + 'px' }"
          role="menu"
        >
          <button
            v-if="codeOf(ctxMail.mail)"
            type="button"
            class="pop-menu-item"
            @click="
              copyRowCode(ctxMail.mail);
              ctxMail = null;
            "
          >
            <Icon name="key" :size="14" />
            <span>安全复制验证码 {{ codeOf(ctxMail.mail) }}</span>
          </button>
          <button
            v-if="ctxMail.mail.source === 'cloud'"
            type="button"
            class="pop-menu-item"
            @click="ctxReply(ctxMail.mail)"
          >
            <Icon name="send" :size="14" />
            <span>快速回复</span>
          </button>
          <button
            v-if="ctxMail.mail.source === 'cloud'"
            type="button"
            class="pop-menu-item"
            @click="ctxForward(ctxMail.mail)"
          >
            <Icon name="forward" :size="14" />
            <span>转发邮件</span>
          </button>
          <button
            type="button"
            class="pop-menu-item"
            @click="
              toggleStar(ctxMail.mail);
              ctxMail = null;
            "
          >
            <Icon
              :name="isStarred(ctxMail.mail) ? 'star-filled' : 'star'"
              :size="14"
              :style="
                isStarred(ctxMail.mail)
                  ? { color: 'var(--salt-star)' }
                  : undefined
              "
            />
            <span>{{ isStarred(ctxMail.mail) ? "取消收藏" : "收藏邮件" }}</span>
          </button>
          <button
            v-if="ctxMail.mail.unread"
            type="button"
            class="pop-menu-item"
            @click="
              mark(ctxMail.mail);
              ctxMail = null;
            "
          >
            <Icon name="check" :size="14" />
            <span>标记已读</span>
          </button>
          <button
            v-if="ctxMail.mail.senderAddress"
            type="button"
            class="pop-menu-item"
            @click="
              copy(ctxMail.mail.senderAddress);
              ctxMail = null;
            "
          >
            <Icon name="copy" :size="14" />
            <span>复制发件人地址</span>
          </button>
          <button
            type="button"
            class="pop-menu-item"
            @click="
              toggleCheckMail(keyOf(ctxMail.mail));
              ctxMail = null;
            "
          >
            <Icon name="check-square" :size="14" />
            <span>批量选择此邮件</span>
          </button>
          <span class="menu-sep" />
          <button
            type="button"
            class="pop-menu-item danger"
            @click="
              remove(ctxMail.mail);
              ctxMail = null;
            "
          >
            <Icon name="trash" :size="14" />
            <span>删除邮件</span>
          </button>
        </div>
      </Transition>
    </Teleport>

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
