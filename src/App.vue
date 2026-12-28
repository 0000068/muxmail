<script setup lang="ts">
import { computed, defineAsyncComponent, ref, onMounted, onBeforeUnmount, watch } from "vue";
import { isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { api } from "./api/ipc";
import {
  action,
  ask,
  batchDelete,
  checkedMails,
  clearLocalStarredAndUiPrefs,
  confirmAction,
  confirmSecondaryAction,
  connectionChanged,
  dismissOpenMenus,
  exitBatchMode,
  filter,
  handleCacheWarning,
  handleTrayFilter,
  init,
  mark,
  mergeIncomingMails,
  openCompose,
  openSettings,
  refresh,
  remove,
  requestCloseCompose,
  restoreCompose,
  s,
  selected,
  selectRelative,
  toggleCheckAllVisible,
  toggleStar,
} from "./stores/app";
import type {
  Filter,
  SyncNewMailsEvent,
  SyncStatus,
  UpdateProgress,
} from "./types/mail";
import TitleBar from "./components/TitleBar.vue";
import OnboardingView from "./components/OnboardingView.vue";
import MailListPane from "./components/MailListPane.vue";
import MailReaderPane from "./components/MailReaderPane.vue";
import NavRail from "./components/NavRail.vue";
import Icon from "./components/Icon.vue";

const SettingsModal = defineAsyncComponent(
  () => import("./components/SettingsModal.vue"),
);
const MailboxDialog = defineAsyncComponent(
  () => import("./components/MailboxDialog.vue"),
);
const ComposeModal = defineAsyncComponent(
  () => import("./components/ComposeModal.vue"),
);
const SetupGuideModal = defineAsyncComponent(
  () => import("./components/SetupGuideModal.vue"),
);

const list = ref<InstanceType<typeof MailListPane>>();
const reader = ref<InstanceType<typeof MailReaderPane>>();
const system = matchMedia("(prefers-color-scheme: dark)");
const isNarrowViewport = ref(
  typeof window !== "undefined" ? window.innerWidth < 980 : false,
);
const isModalOpen = computed(
  () =>
    Boolean(
      s.settings ||
        s.confirm ||
        s.boxDialog ||
        (s.compose && !s.composeMinimized) ||
        s.guide,
    ),
);

function applyTheme() {
  const resolved =
    s.cfg.theme === "system" ? (system.matches ? "dark" : "light") : s.cfg.theme;
  s.resolvedTheme = resolved;
  document.documentElement.dataset.theme = resolved;
}

function resetCorruptConfig() {
  ask(
    "重置损坏的本地配置文件并清空本地缓存？若需保留原配置内容，请先手动备份后再继续。",
    async () => {
      await api.clear();
      clearLocalStarredAndUiPrefs();
      await connectionChanged();
    },
    { confirmLabel: "重置本地配置" },
  );
}

watch(() => s.cfg.theme, applyTheme, { immediate: true });

function keys(e: KeyboardEvent) {
  if (e.isComposing || e.altKey || e.metaKey) return;
  if (e.key === "Escape") {
    e.preventDefault();
    if (dismissOpenMenus()) return;
    if (s.menu) s.menu = false;
    else if (s.confirm) s.confirm = null;
    else if (s.guide) s.guide = false;
    else if (s.compose && !s.composeMinimized) requestCloseCompose();
    else if (s.boxDialog) s.boxDialog = "";
    else if (s.settings) s.settings = false;
    else if (isNarrowViewport.value && s.sidebarOpen) s.sidebarOpen = false;
    else if (reader.value?.blurQuickReply()) list.value?.scrollSelectedIntoView();
    else if (s.batchMode) exitBatchMode();
    else if (s.search) s.search = "";
    else if (s.onboarding) return;
    else {
      const active = document.activeElement as HTMLElement | null;
      if (
        active?.closest?.("input,textarea,select,[contenteditable=true]")
      ) {
        active.blur();
        return;
      }
      if (isTauri()) void action(api.hide);
    }
    return;
  }

  const modalOpen =
    s.settings ||
    s.confirm ||
    s.boxDialog ||
    (s.compose && !s.composeMinimized) ||
    s.guide ||
    s.onboarding;
  if (modalOpen) return;

  if (e.ctrlKey && !e.shiftKey) {
    const key = e.key.toLowerCase();
    if (key === ",") {
      e.preventDefault();
      openSettings();
      return;
    }
    if (key === "k") {
      e.preventDefault();
      list.value?.focusSearch();
      return;
    }
    if (key === "n" && s.cfg.cloudMail) {
      e.preventDefault();
      openCompose();
      return;
    }
    if (
      (e.target as HTMLElement)?.closest(
        "input,textarea,select,[contenteditable=true]",
      )
    )
      return;
    if (key === "a" && s.batchMode) {
      e.preventDefault();
      toggleCheckAllVisible();
      return;
    }
    if (key === "r") {
      e.preventDefault();
      void refresh();
      return;
    }
    if (["1", "2", "3"].includes(e.key)) {
      e.preventDefault();
      filter((["all", "cloud", "temp"] as const)[Number(e.key) - 1]);
      return;
    }
    return;
  }

  if (e.ctrlKey || e.shiftKey) return;
  if (
    (e.target as HTMLElement)?.closest(
      "input,textarea,select,[contenteditable=true]",
    )
  )
    return;

  const down = e.key === "ArrowDown" || e.key === "j";
  if (down || e.key === "ArrowUp" || e.key === "k") {
    e.preventDefault();
    const delta = down ? 1 : -1;
    if (s.batchMode) list.value?.moveBatchFocus(delta);
    else {
      selectRelative(delta);
      list.value?.scrollSelectedIntoView();
    }
  } else if (e.key === "Delete") {
    if (s.batchMode) {
      if (checkedMails.value.length) {
        e.preventDefault();
        batchDelete();
      }
    } else if (selected.value) {
      e.preventDefault();
      remove(selected.value);
    }
  } else if (e.key.toLowerCase() === "u") {
    e.preventDefault();
    s.unreadOnly = !s.unreadOnly;
  } else if (s.batchMode) {
    return;
  } else if (e.key === "m" && selected.value?.unread) {
    e.preventDefault();
    void mark(selected.value);
  } else if (e.key.toLowerCase() === "r" && selected.value?.source === "cloud") {
    e.preventDefault();
    reader.value?.focusQuickReply();
  } else if (e.key.toLowerCase() === "s" && selected.value) {
    e.preventDefault();
    toggleStar(selected.value);
  }
}

const unlisteners: (() => void)[] = [];
let disposed = false;
let lastWinWidth = typeof window !== "undefined" ? window.innerWidth : 1200;

function onWinResize() {
  const w = window.innerWidth;
  isNarrowViewport.value = w < 980;
  if (lastWinWidth >= 980 && w < 980) {
    s.sidebarOpen = false;
  } else if (lastWinWidth < 980 && w >= 980) {
    s.sidebarOpen = true;
  }
  lastWinWidth = w;
}

onMounted(async () => {
  if (window.innerWidth < 980) {
    isNarrowViewport.value = true;
    s.sidebarOpen = false;
  }
  window.addEventListener("resize", onWinResize);
  window.addEventListener("keydown", keys);
  system.addEventListener("change", applyTheme);
  // Register real-time listeners BEFORE init() so background sync events emitted
  // during startup hydration are buffered and merged instead of dropped.
  if (isTauri() && !disposed) {
    const subs = await Promise.all([
      listen<Filter>("tray:filter", (e) => {
        handleTrayFilter(e.payload);
      }),
      listen<SyncNewMailsEvent>("sync:new-mails", (e) => {
        mergeIncomingMails(e.payload.mails);
      }),
      listen<SyncStatus>("sync:status", (e) => {
        Object.assign(s.syncStatus, e.payload);
        s.cfg.dnd = e.payload.dnd;
      }),
      listen<boolean>("app:dnd", (e) => {
        s.cfg.dnd = e.payload;
        s.syncStatus.dnd = e.payload;
      }),
      listen<UpdateProgress>("update:progress", (e) => {
        s.updateProgress = e.payload;
      }),
      listen<string>("cache:warning", (e) => {
        handleCacheWarning(e.payload);
      }),
    ]);
    if (disposed) {
      for (const fn of subs) fn();
      return;
    }
    unlisteners.push(...subs);
  }
  if (!disposed) {
    await init();
  }
});

onBeforeUnmount(() => {
  disposed = true;
  for (const fn of unlisteners) fn();
  unlisteners.length = 0;
  window.removeEventListener("resize", onWinResize);
  window.removeEventListener("keydown", keys);
  system.removeEventListener("change", applyTheme);
});
</script>
<template>
  <TitleBar v-if="!s.ready || s.onboarding" />
  <div v-if="s.startupError" class="err-banner app-top-banner">
    <span>无法打开本地配置：{{ s.startupError }}</span>
    <button type="button" @click="resetCorruptConfig">重置配置</button>
  </div>
  <div
    v-if="!s.onboarding && (s.cfg.cloudDecryptError || s.cfg.tempDecryptError)"
    class="err-banner app-top-banner"
  >
    <span>
      {{ s.cfg.cloudDecryptError || s.cfg.tempDecryptError }}
    </span>
    <button type="button" @click="openSettings('connections')">去重连</button>
  </div>
  <Transition name="page" mode="out-in">
    <OnboardingView
      v-if="s.ready && s.onboarding"
      :key="'onboarding-' + s.onboardingRevision"
    />
    <main
      v-else-if="s.ready"
      key="workspace"
      class="workspace"
      :class="{ 'narrow-vp': isNarrowViewport, 'modal-dimmed': isModalOpen }"
    >
      <div
        v-if="isNarrowViewport && s.sidebarOpen"
        class="rail-overlay-scrim"
        aria-hidden="true"
        @click="s.sidebarOpen = false"
      />
      <NavRail :overlay="isNarrowViewport" :inert-chrome="isModalOpen" />
      <MailListPane
        ref="list"
        :narrow="isNarrowViewport"
        :inert-chrome="isModalOpen"
        @quick-reply="reader?.focusQuickReply()"
      />
      <MailReaderPane
        ref="reader"
        :inert-chrome="isModalOpen"
        @shortcut="keys"
      />
    </main>
  </Transition>
  <Transition name="modal"><SettingsModal v-if="s.settings" /></Transition>
  <Transition name="modal"><MailboxDialog v-if="s.boxDialog" /></Transition>
  <Transition name="modal">
    <ComposeModal v-if="s.compose && !s.composeMinimized" />
  </Transition>
  <Transition name="pop">
    <div v-if="s.compose && s.composeMinimized" class="draft-restore-pill">
      <button type="button" class="draft-restore-main" @click="restoreCompose">
        <Icon name="edit" :size="13" />
        <span class="truncate">
          继续草稿{{ s.compose.subject ? `：${s.compose.subject}` : "" }}
        </span>
      </button>
      <button
        type="button"
        class="icon-btn"
        style="width: 22px; height: 22px"
        title="放弃草稿"
        aria-label="放弃草稿"
        @click="requestCloseCompose"
      >
        <Icon name="close" :size="12" />
      </button>
    </div>
  </Transition>
  <Transition name="modal"><SetupGuideModal v-if="s.guide" /></Transition>
  <Transition name="modal">
    <div v-if="s.confirm" class="overlay" @click.self="s.confirm = null">
      <div class="modal small" role="alertdialog" aria-modal="true">
        <div class="modal-head">
          <h2>确认操作</h2>
        </div>
        <p style="color: var(--salt-sub-text); line-height: 1.55">
          {{ s.confirm.title }}
        </p>
        <div class="modal-foot">
          <button autofocus @click="s.confirm = null">取消</button>
          <button
            v-if="s.confirm.secondaryLabel && s.confirm.secondaryAction"
            type="button"
            @click="confirmSecondaryAction"
          >
            {{ s.confirm.secondaryLabel }}
          </button>
          <button class="danger-btn" @click="confirmAction">
            {{ s.confirm.confirmLabel || "确认执行" }}
          </button>
        </div>
      </div>
    </div>
  </Transition>
  <Transition name="toast">
    <div
      v-if="s.notice"
      class="notice"
      :class="{ 'is-error': s.noticeKind === 'error' }"
      role="status"
    >
      <Icon
        :name="s.noticeKind === 'error' ? 'alert' : 'check-circle'"
        :size="15"
        class="notice-icon"
      />
      <span>{{ s.notice }}</span>
    </div>
  </Transition>
</template>
