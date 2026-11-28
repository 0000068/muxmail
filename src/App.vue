<script setup lang="ts">
import { ref, onMounted, onBeforeUnmount, watch } from "vue";
import { isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { api } from "./api/ipc";
import {
  action,
  confirmAction,
  filter,
  init,
  mark,
  refresh,
  remove,
  s,
  selected,
  selectRelative,
} from "./stores/app";
import type { Filter } from "./types/mail";
import TitleBar from "./components/TitleBar.vue";
import OnboardingView from "./components/OnboardingView.vue";
import MailListPane from "./components/MailListPane.vue";
import MailReaderPane from "./components/MailReaderPane.vue";
import NavDrawer from "./components/NavDrawer.vue";
import SettingsModal from "./components/SettingsModal.vue";
import MailboxDialog from "./components/MailboxDialog.vue";
import Icon from "./components/Icon.vue";

const list = ref<InstanceType<typeof MailListPane>>();
const system = matchMedia("(prefers-color-scheme: dark)");

function applyTheme() {
  const resolved =
    s.cfg.theme === "system" ? (system.matches ? "dark" : "light") : s.cfg.theme;
  s.resolvedTheme = resolved;
  document.documentElement.dataset.theme = resolved;
}

watch(() => s.cfg.theme, applyTheme, { immediate: true });

function keys(e: KeyboardEvent) {
  if (e.isComposing || e.altKey || e.metaKey) return;
  if (e.key === "Escape") {
    e.preventDefault();
    if (s.menu) s.menu = false;
    else if (s.confirm) s.confirm = null;
    else if (s.boxDialog) s.boxDialog = "";
    else if (s.settings) s.settings = false;
    else if (s.drawer) s.drawer = false;
    else if (s.search) s.search = "";
    else if (isTauri()) void action(api.hide);
    return;
  }

  const modalOpen =
    s.settings || s.confirm || s.drawer || s.boxDialog || s.onboarding;
  if (modalOpen) return;

  if (e.ctrlKey && !e.shiftKey) {
    if (e.key.toLowerCase() === "k") {
      e.preventDefault();
      list.value?.focusSearch();
      return;
    }
    if (
      (e.target as HTMLElement)?.closest(
        "input,textarea,select,[contenteditable=true]",
      )
    )
      return;
    if (e.key.toLowerCase() === "r") {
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

  if (e.key === "ArrowDown" || e.key === "j") {
    e.preventDefault();
    selectRelative(1);
    list.value?.scrollSelectedIntoView();
  } else if (e.key === "ArrowUp" || e.key === "k") {
    e.preventDefault();
    selectRelative(-1);
    list.value?.scrollSelectedIntoView();
  } else if (e.key === "Delete" && selected.value) {
    e.preventDefault();
    remove(selected.value);
  } else if (e.key === "m" && selected.value?.unread) {
    e.preventDefault();
    void mark(selected.value);
  }
}

let off: (() => void) | undefined,
  disposed = false;

onMounted(async () => {
  window.addEventListener("keydown", keys);
  system.addEventListener("change", applyTheme);
  await init();
  if (isTauri() && !disposed) {
    const unlisten = await listen<Filter>("tray:filter", (e) => {
      if (!s.onboarding) {
        s.settings = false;
        s.boxDialog = "";
        filter(e.payload);
      }
    });
    if (disposed) unlisten();
    else off = unlisten;
  }
});

onBeforeUnmount(() => {
  disposed = true;
  off?.();
  window.removeEventListener("keydown", keys);
  system.removeEventListener("change", applyTheme);
});
</script>
<template>
  <TitleBar />
  <div v-if="s.startupError" class="err-banner" style="margin: 10px">
    <span>无法打开本地配置：{{ s.startupError }}</span>
  </div>
  <Transition name="page" mode="out-in">
    <OnboardingView
      v-if="s.ready && s.onboarding"
      :key="'onboarding-' + s.onboardingRevision"
    />
    <main v-else-if="s.ready" key="workspace" class="workspace">
      <MailListPane ref="list" />
      <MailReaderPane @shortcut="keys" />
    </main>
  </Transition>
  <Transition name="drawer"><NavDrawer v-if="s.drawer" /></Transition>
  <Transition name="modal"><SettingsModal v-if="s.settings" /></Transition>
  <Transition name="modal"><MailboxDialog v-if="s.boxDialog" /></Transition>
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
          <button class="danger-btn" @click="confirmAction">确认执行</button>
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
