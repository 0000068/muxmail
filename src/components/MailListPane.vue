<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref } from "vue";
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
  batchDelete,
  batchMarkRead,
  checkedMails,
  copy,
  copyJwt,
  destroy,
  exitBatchMode,
  forwardMail,
  isStarred,
  mark,
  markAllVisibleRead,
  openSettings,
  prefs,
  refresh,
  remove,
  searchHistory,
  toggleBatchMode,
  toggleCheckAllVisible,
  toggleCheckMail,
  toggleStar,
  visible,
  visibleUnreadCount,
} from "../stores/app";
import type { UnifiedMail } from "../types/mail";
import Icon from "./Icon.vue";

const emit = defineEmits<{ quickReply: [] }>();

const searchBox = ref<HTMLInputElement>();
const listRef = ref<HTMLElement>();
const copiedCodeKey = ref("");
const copiedTempHeader = ref(false);
const ctxMail = ref<{ mail: UnifiedMail; x: number; y: number } | null>(null);
let codeTimer: ReturnType<typeof setTimeout> | undefined;
let hdrTimer: ReturnType<typeof setTimeout> | undefined;

async function copyRowCode(m: UnifiedMail) {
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

const lastSyncText = computed(() => {
  if (!s.lastSyncedAt) return "同步刷新邮件 (Ctrl+R)";
  const d = new Date(s.lastSyncedAt);
  const hh = String(d.getHours()).padStart(2, "0");
  const mm = String(d.getMinutes()).padStart(2, "0");
  return `上次同步 ${hh}:${mm} · 点击刷新 (Ctrl+R)`;
});

function hasRealSubject(m: UnifiedMail): boolean {
  const raw = (m.subject || "").trim();
  return Boolean(raw && raw !== "无主题" && raw !== "(无主题)");
}

function rowHeadline(m: UnifiedMail): string {
  if (hasRealSubject(m)) return m.subject.trim();
  return preview(m) || "（无正文内容）";
}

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

const errorRows = computed(() =>
  keyedRows(s.errors, (e) => JSON.stringify([e.source, e.address, e.message])),
);

function onRowClick(e: MouseEvent, m: UnifiedMail) {
  const k = keyOf(m);
  if (s.batchMode || e.ctrlKey || e.metaKey || e.shiftKey) {
    toggleCheckMail(k, e.shiftKey);
    return;
  }
  s.selected = k;
}

function openMailContext(e: MouseEvent, mail: UnifiedMail) {
  const x = Math.min(e.clientX, window.innerWidth - 216);
  const y = Math.min(e.clientY, window.innerHeight - 280);
  ctxMail.value = { mail, x, y };
}

function ctxReply(mail: UnifiedMail) {
  ctxMail.value = null;
  s.selected = keyOf(mail);
  void nextTick(() => emit("quickReply"));
}

function ctxForward(mail: UnifiedMail) {
  ctxMail.value = null;
  forwardMail(mail);
}

function onDocDown(e: MouseEvent) {
  if (ctxMail.value && !(e.target as HTMLElement)?.closest?.(".ctx-menu")) {
    ctxMail.value = null;
  }
}

onMounted(() => document.addEventListener("mousedown", onDocDown));
onBeforeUnmount(() => document.removeEventListener("mousedown", onDocDown));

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
        <div class="row" style="gap: 2px; flex: none">
          <template v-if="s.filter === 'temp' && s.address">
            <button
              type="button"
              class="icon-btn list-tool-btn"
              title="复制当前临时地址"
              aria-label="复制当前临时地址"
              @click="copyCurrentTemp"
            >
              <Icon :name="copiedTempHeader ? 'check' : 'copy'" :size="14" />
            </button>
            <button
              type="button"
              class="icon-btn list-tool-btn"
              title="复制凭证 (JWT)"
              aria-label="复制凭证"
              @click="copyJwt(s.address)"
            >
              <Icon name="key" :size="13" />
            </button>
            <button
              type="button"
              class="icon-btn list-tool-btn danger-hover"
              title="销毁此临时邮箱"
              aria-label="销毁此临时邮箱"
              @click="destroy(s.address)"
            >
              <Icon name="trash" :size="13" />
            </button>
          </template>

          <button
            v-if="visibleUnreadCount > 0 && !s.batchMode"
            type="button"
            class="icon-btn list-tool-btn"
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
            class="icon-btn list-tool-btn"
            :class="{ active: s.batchMode }"
            :title="s.batchMode ? '退出批量管理 (Esc)' : '批量管理邮件（支持 Ctrl/Shift 多选）'"
            aria-label="批量管理"
            :aria-pressed="s.batchMode"
            @click="toggleBatchMode"
          >
            <Icon name="check-square" :size="14" />
          </button>

          <button
            type="button"
            class="icon-btn list-tool-btn"
            :title="lastSyncText"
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
        <button
          type="button"
          class="sort-toggle-btn"
          :class="{ active: s.sortAsc }"
          :title="s.sortAsc ? '当前：最早优先（点击切最新优先）' : '当前：最新优先（点击切最早优先）'"
          aria-label="切换排序顺序"
          @click="s.sortAsc = !s.sortAsc"
        >
          <Icon :name="s.sortAsc ? 'sort-asc' : 'sort-desc'" :size="13" />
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
            <Icon name="check" :size="13" />
            <span>已读</span>
          </button>
          <button
            type="button"
            class="danger-btn batch-act-btn"
            :disabled="s.batchBusy || checkedMails.length === 0"
            title="批量删除选中邮件"
            @click="batchDelete"
          >
            <Icon name="trash" :size="13" />
            <span>删除</span>
          </button>
          <button
            type="button"
            class="icon-btn"
            style="width: 26px; height: 26px"
            title="退出批量管理 (Esc)"
            aria-label="退出批量管理"
            @click="exitBatchMode"
          >
            <Icon name="close" :size="13" />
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
          :class="{
            selected: !s.batchMode && s.selected === keyOf(m),
            checked: s.batchMode && s.checkedKeys.includes(keyOf(m)),
            unread: m.unread,
          }"
          @click="onRowClick($event, m)"
          @contextmenu.prevent="openMailContext($event, m)"
          @keydown.enter.prevent="
            s.batchMode ? toggleCheckMail(keyOf(m)) : (s.selected = keyOf(m))
          "
          @keydown.space.prevent="
            s.batchMode ? toggleCheckMail(keyOf(m)) : (s.selected = keyOf(m))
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
          <span
            v-else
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
              <span class="mail-sender-wrap">
                <span class="mail-sender">{{ sender(m) }}</span>
                <span
                  v-if="!hasRealSubject(m)"
                  class="source-chip subtle"
                  :class="{ temp: m.source === 'temp' }"
                >
                  {{ sourceLabel(m, s.kind === 1) }}
                </span>
              </span>
              <time class="mail-time tabular">{{ timeOf(m) }}</time>
            </span>
            <span class="mail-mid">
              <span
                class="mail-subject"
                :class="{ 'as-preview': !hasRealSubject(m) }"
              >
                {{ rowHeadline(m) }}
              </span>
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
                <Icon
                  v-if="isStarred(m)"
                  name="star-filled"
                  :size="11"
                  class="star-indicator"
                />
                <i v-if="m.unread" class="unread-dot" />
              </span>
            </span>
            <span v-if="hasRealSubject(m)" class="mail-bot">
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

          <span v-if="!s.batchMode" class="row-quick-actions" @click.stop>
            <button
              type="button"
              class="quick-icon-btn"
              :class="{ starred: isStarred(m) }"
              :title="isStarred(m) ? '取消收藏 (S)' : '收藏邮件 (S)'"
              :aria-label="isStarred(m) ? '取消收藏' : '收藏邮件'"
              @click="toggleStar(m)"
            >
              <Icon :name="isStarred(m) ? 'star-filled' : 'star'" :size="13" />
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
        </div>
      </div>

      <div v-if="!visible.length && !s.loading" class="list-empty">
        <Icon name="inbox" :size="24" />
        <span>
          {{
            s.filter === "starred" && !s.search && !s.unreadOnly
              ? "暂无收藏邮件"
              : s.unreadOnly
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
            <span>复制验证码 {{ codeOf(ctxMail.mail) }}</span>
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
