<script setup lang="ts">
import { computed, onMounted, onBeforeUnmount, ref } from "vue";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { isTauri } from "@tauri-apps/api/core";
import { action, s } from "../stores/app";
const win = isTauri() ? getCurrentWindow() : null,
  maximized = ref(false);
let stop: (() => void) | undefined,
  disposed = false;
onMounted(async () => {
  if (!win) return;
  const update = async () => {
    maximized.value = await win.isMaximized();
  };
  const off = await win.onResized(() => void action(update));
  if (disposed) off();
  else {
    stop = off;
    await action(update);
  }
});
onBeforeUnmount(() => {
  disposed = true;
  stop?.();
});
const status = computed(() =>
  s.errors.length
    ? "连接需检查"
    : s.cfg.cloudMail && s.cfg.tempMail
      ? "双邮局已连接"
      : s.cfg.cloudMail
        ? "主力已连接"
        : s.cfg.tempMail
          ? "临时已连接"
          : "尚未连接",
);
</script>
<template>
  <header class="titlebar" data-tauri-drag-region>
    <button title="导航菜单" @click="s.drawer = !s.drawer">☰</button>
    <strong data-tauri-drag-region>MuxMail</strong>
    <button class="status" @click="s.settings = true">
      <i :class="{ online: !s.errors.length && !s.cfg.needsOnboarding }" />
      {{ status }}
    </button>
    <div class="drag" data-tauri-drag-region></div>
    <button aria-label="最小化" @click="win && action(() => win!.minimize())">
      <svg viewBox="0 0 16 16"><path d="M3 9h10" /></svg>
    </button>
    <button
      :aria-label="maximized ? '还原' : '最大化'"
      @click="win && action(() => win!.toggleMaximize())"
    >
      <svg viewBox="0 0 16 16">
        <path :d="maximized ? 'M5 3h8v8 M3 5h8v8H3z' : 'M3 3h10v10H3z'" />
      </svg>
    </button>
    <button
      class="window-close"
      aria-label="关闭"
      @click="win && action(() => win!.close())"
    >
      <svg viewBox="0 0 16 16"><path d="m3 3 10 10m0-10L3 13" /></svg>
    </button>
  </header>
</template>
