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
  copy,
  changeListScope,
  filter,
  makeBox,
  mark,
  openCompose,
  prefs,
  refresh,
  remove,
  searchHistory,
  unreadCounts,
  visible,
} from "../stores/app";
import type { Filter } from "../types/mail";
import Icon from "./Icon.vue";
import SaltSelect, { type SelectOption } from "./SaltSelect.vue";

const options: [Filter, string][] = [
  ["all", "全部"],
  ["cloud", "主力"],
  ["temp", "临时"],
];
const searchBox = ref<HTMLInputElement>();
const listRef = ref<HTMLElement>();
const footerRef = ref<HTMLElement>();
const copiedCodeKey = ref("");
let codeTimer: ReturnType<typeof setTimeout> | undefined;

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

const activeFilterIdx = computed(() =>
  Math.max(
    0,
    options.findIndex(([f]) => f === s.filter),
  ),
);

const errorRows = computed(() =>
  keyedRows(s.errors, (e) => JSON.stringify([e.source, e.address, e.message])),
);

const accountOptions = computed<SelectOption[]>(() => [
  { value: "", label: "全部地址" },
  ...s.accounts.map((a) => ({ value: String(a.accountId), label: a.email })),
]);

const accountValue = computed({
  get: () => (s.account === null ? "" : String(s.account)),
  set: (v: string) => {
    s.account = v === "" ? null : Number(v);
    changeListScope();
  },
});

const tempBoxOptions = computed<SelectOption[]>(() => [
  { value: "", label: "所有临时邮箱" },
  ...(s.cfg.tempMail?.mailboxes ?? []).map((b) => ({
    value: b.address,
    label: b.address,
    meta: b.invalid ? "凭证已失效" : undefined,
  })),
]);

function setKind(k: 0 | 1) {
  if (s.kind === k) return;
  s.kind = k;
  changeListScope();
}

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
      Math.max(260, Math.min(460, initial + e.clientX - start)),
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

function tempDialog(mode: "create" | "import") {
  s.menu = false;
  s.boxDialog = mode;
}

function onDocDown(e: MouseEvent) {
  if (s.menu && footerRef.value && !footerRef.value.contains(e.target as Node)) {
    s.menu = false;
  }
}

onMounted(() => document.addEventListener("mousedown", onDocDown));
onBeforeUnmount(() => document.removeEventListener("mousedown", onDocDown));
</script>
<template>
  <section class="list-pane" :style="{ width: width + 'px' }">
    <div class="list-controls">
      <div class="search-row">
        <div class="search-well">
          <Icon name="search" :size="15" class="search-icon" />
          <input
            ref="searchBox"
            v-model="s.search"
            aria-label="搜索邮件"
            placeholder="搜索邮件、地址、验证码"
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
        <button
          type="button"
          class="top-refresh-btn"
          title="同步刷新邮件 (Ctrl+R)"
          aria-label="同步刷新邮件"
          :disabled="s.loading"
          @click="refresh()"
        >
          <Icon name="refresh" :size="15" :class="{ spin: s.loading }" />
        </button>
      </div>

      <div
        class="segments sliding"
        role="tablist"
        aria-label="邮局筛选"
        :style="{ '--seg-count': options.length, '--seg-idx': activeFilterIdx }"
      >
        <span class="seg-slider" aria-hidden="true" />
        <button
          v-for="[f, label] in options"
          :key="f"
          type="button"
          role="tab"
          class="seg-btn"
          :class="{ active: s.filter === f }"
          :aria-selected="s.filter === f"
          @click="filter(f)"
        >
          <span>{{ label }}</span>
          <span v-if="unreadCounts[f] > 0" class="seg-count">
            {{ unreadCounts[f] > 99 ? "99+" : unreadCounts[f] }}
          </span>
        </button>
      </div>

      <div
        class="accordion allow-overflow"
        :class="{ open: s.filter !== 'all' }"
      >
        <div class="accordion-inner">
          <div
            v-if="s.filter === 'cloud'"
            key="cloud-sub"
            class="sub-filters tab-pane-enter"
          >
            <div
              class="mini-pills sliding"
              :style="{ '--seg-count': 2, '--seg-idx': s.kind }"
            >
              <span class="seg-slider" aria-hidden="true" />
              <button
                type="button"
                class="mini-pill"
                :class="{ active: s.kind === 0 }"
                @click="setKind(0)"
              >
                收件箱
              </button>
              <button
                type="button"
                class="mini-pill"
                :class="{ active: s.kind === 1 }"
                @click="setKind(1)"
              >
                已发
              </button>
            </div>
            <SaltSelect
              v-model="accountValue"
              :options="accountOptions"
              aria-label="主力地址"
            />
          </div>

          <div
            v-else-if="s.filter === 'temp'"
            key="temp-sub"
            class="sub-filters tab-pane-enter"
          >
            <SaltSelect
              v-model="s.address"
              :options="tempBoxOptions"
              aria-label="临时邮箱筛选"
            />
            <button
              v-if="s.address"
              type="button"
              class="icon-btn"
              style="
                width: 32px;
                height: 32px;
                background: var(--salt-subtle-btn);
                box-shadow: var(--salt-shadow-btn);
              "
              title="复制当前临时地址"
              aria-label="复制当前临时地址"
              @click="copy(s.address)"
            >
              <Icon name="copy" :size="14" />
            </button>
          </div>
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
          <span>离线模式 · 显示本地缓存邮件</span>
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
        <button type="button" @click="s.settings = true">去重连</button>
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
        :key="`${s.filter}-${s.kind}`"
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

    <footer ref="footerRef" class="list-footer">
      <div v-if="s.cfg.tempMail" class="split-btn">
        <button
          type="button"
          class="primary split-btn-main"
          :disabled="s.busy || s.cfg.tempMail?.enableUserCreateEmail === false"
          @click="makeBox()"
        >
          <Icon
            :name="s.busy ? 'refresh' : 'bolt'"
            :size="14"
            :class="{ spin: s.busy }"
          />
          <span>{{ s.busy ? "创建中…" : "一键临时邮箱" }}</span>
        </button>
        <button
          type="button"
          class="primary split-btn-caret"
          aria-label="更多临时邮箱操作"
          :aria-expanded="s.menu"
          @click="s.menu = !s.menu"
        >
          <Icon
            name="chevron-down"
            :size="14"
            :style="{
              transform: s.menu ? 'rotate(180deg)' : undefined,
              transition: 'transform 0.24s var(--ease-spring)',
            }"
          />
        </button>
      </div>

      <button
        v-if="s.cfg.cloudMail && s.cfg.tempMail"
        type="button"
        class="compose-dock-btn"
        title="撰写新邮件 (Ctrl+N)"
        @click="openCompose()"
      >
        <Icon name="edit" :size="14" />
        <span>写邮件</span>
      </button>

      <button
        v-else-if="s.cfg.cloudMail"
        type="button"
        class="primary dock-full-btn"
        @click="openCompose()"
      >
        <Icon name="edit" :size="14" />
        <span>撰写新邮件</span>
      </button>

      <Transition name="pop">
        <div v-if="s.menu" class="pop-menu">
          <button
            type="button"
            class="pop-menu-item"
            :disabled="!s.cfg.tempMail?.enableUserCreateEmail"
            @click="makeBox()"
          >
            <Icon name="bolt" :size="15" />
            <span>普通临时邮箱</span>
          </button>
          <button
            type="button"
            class="pop-menu-item"
            :disabled="
              !s.cfg.tempMail?.enableUserCreateEmail ||
              !s.cfg.tempMail?.randomSubdomainDomains.length
            "
            @click="makeBox(true)"
          >
            <Icon name="sparkle" :size="15" />
            <span>随机二级子域创建</span>
          </button>
          <button
            type="button"
            class="pop-menu-item"
            :disabled="!s.cfg.tempMail?.enableUserCreateEmail"
            @click="tempDialog('create')"
          >
            <Icon name="plus" :size="15" />
            <span>自定义前缀 / 域名</span>
          </button>
          <button
            type="button"
            class="pop-menu-item"
            @click="tempDialog('import')"
          >
            <Icon name="import" :size="15" />
            <span>粘贴凭证 (JWT) 导入</span>
          </button>
        </div>
      </Transition>
    </footer>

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
