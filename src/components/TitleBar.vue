<script setup lang="ts">
import { computed, onMounted, onBeforeUnmount, ref } from "vue";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { isTauri } from "@tauri-apps/api/core";
import { action, s, toggleQuickTheme } from "../stores/app";
import Icon from "./Icon.vue";

const win = isTauri() ? getCurrentWindow() : null;
const maximized = ref(false);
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
    ? "连接异常"
    : s.cfg.cloudMail && s.cfg.tempMail
      ? "双邮局"
      : s.cfg.cloudMail
        ? s.cfg.cloudMail.label || "主力邮局"
        : s.cfg.tempMail
          ? s.cfg.tempMail.label || "临时邮箱"
          : "未连接",
);
</script>
<template>
  <header class="titlebar" data-tauri-drag-region>
    <button
      class="titlebar-menu"
      title="导航菜单"
      aria-label="导航菜单"
      @click="s.drawer = !s.drawer"
    >
      <Icon name="menu" :size="15" />
    </button>
    <div class="titlebar-brand" data-tauri-drag-region>
      <strong>MuxMail</strong>
    </div>
    <button
      class="titlebar-status"
      title="连接与设置"
      @click="s.settings = true"
    >
      <i
        class="status-dot"
        :class="{
          online: !s.errors.length && !s.cfg.needsOnboarding,
          error: s.errors.length > 0,
        }"
      />
      <span>{{ status }}</span>
    </button>
    <div class="titlebar-drag" data-tauri-drag-region />
    <button
      class="titlebar-tool"
      :title="s.resolvedTheme === 'dark' ? '切换为浅色' : '切换为深色'"
      :aria-label="s.resolvedTheme === 'dark' ? '切换为浅色' : '切换为深色'"
      @click="toggleQuickTheme"
    >
      <Icon :name="s.resolvedTheme === 'dark' ? 'sun' : 'moon'" :size="14" />
    </button>
    <div class="win-controls">
      <button
        class="win-btn"
        aria-label="最小化"
        @click="win && action(() => win!.minimize())"
      >
        <Icon name="minimize" :size="13" />
      </button>
      <button
        class="win-btn"
        :aria-label="maximized ? '还原' : '最大化'"
        @click="win && action(() => win!.toggleMaximize())"
      >
        <Icon :name="maximized ? 'restore' : 'maximize'" :size="12" />
      </button>
      <button
        class="win-btn close"
        aria-label="关闭"
        @click="win && action(() => win!.close())"
      >
        <Icon name="close" :size="13" />
      </button>
    </div>
  </header>
</template>
