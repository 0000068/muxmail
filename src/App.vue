<script setup lang="ts">
import { ref, onMounted, onBeforeUnmount, watch } from "vue";
import { isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { api } from "./api/ipc";
import { action, confirmAction, filter, init, refresh, s } from "./stores/app";
import type { Filter } from "./types/mail";
import TitleBar from "./components/TitleBar.vue";
import OnboardingView from "./components/OnboardingView.vue";
import MailListPane from "./components/MailListPane.vue";
import MailReaderPane from "./components/MailReaderPane.vue";
import NavDrawer from "./components/NavDrawer.vue";
import SettingsModal from "./components/SettingsModal.vue";
import MailboxDialog from "./components/MailboxDialog.vue";
const list = ref<InstanceType<typeof MailListPane>>(),
  system = matchMedia("(prefers-color-scheme: dark)");
function theme() {
  document.documentElement.dataset.theme =
    s.cfg.theme === "system"
      ? system.matches
        ? "dark"
        : "light"
      : s.cfg.theme;
}
watch(() => s.cfg.theme, theme, { immediate: true });
function keys(e: KeyboardEvent) {
  if (e.isComposing || e.altKey || e.shiftKey || e.metaKey) return;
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
  if (
    !e.ctrlKey ||
    s.settings ||
    s.confirm ||
    s.drawer ||
    s.boxDialog ||
    s.onboarding
  )
    return;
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
  }
  if (["1", "2", "3"].includes(e.key)) {
    e.preventDefault();
    filter((["all", "cloud", "temp"] as const)[Number(e.key) - 1]);
  }
}
let off: (() => void) | undefined,
  disposed = false;
onMounted(async () => {
  window.addEventListener("keydown", keys);
  system.addEventListener("change", theme);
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
  system.removeEventListener("change", theme);
});
</script>
<template>
  <TitleBar />
  <p v-if="s.startupError" class="banner error">
    无法打开本地配置：{{ s.startupError }}
  </p>
  <template v-if="s.ready">
    <OnboardingView v-if="s.onboarding" :key="s.onboardingRevision" />
    <main v-else class="workspace">
      <MailListPane ref="list" />
      <MailReaderPane @shortcut="keys" />
    </main>
  </template>
  <Transition name="drawer"><NavDrawer v-if="s.drawer" /></Transition>
  <SettingsModal v-if="s.settings" />
  <MailboxDialog v-if="s.boxDialog" />
  <div v-if="s.confirm" class="overlay">
    <div class="modal small" role="alertdialog" aria-modal="true">
      <h3>{{ s.confirm.title }}</h3>
      <div class="row">
        <button autofocus @click="s.confirm = null">取消</button>
        <button class="danger" @click="confirmAction">确认操作</button>
      </div>
    </div>
  </div>
  <div v-if="s.notice" class="notice" role="status">{{ s.notice }}</div>
</template>
