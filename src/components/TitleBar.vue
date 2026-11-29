<script setup lang="ts">
import { computed, onMounted, onBeforeUnmount, ref } from "vue";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { isTauri } from "@tauri-apps/api/core";
import {
  action,
  openSettings,
  s,
  toggleDnd,
  toggleQuickTheme,
} from "../stores/app";
import AppLogo from "./AppLogo.vue";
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

const hasError = computed(
  () => s.errors.length > 0 || s.syncStatus.cloudMode === "auth_expired",
);

const status = computed(() =>
  s.syncStatus.cloudMode === "auth_expired"
    ? "凭证过期"
    : s.usingCache
      ? "离线缓存"
      : s.errors.length
        ? "连接异常"
        : s.cfg.cloudMail && s.cfg.tempMail
          ? "双邮局"
          : s.cfg.cloudMail
            ? s.cfg.cloudMail.label || "主力邮局"
            : s.cfg.tempMail
              ? s.cfg.tempMail.label || "临时邮箱"
              : "未连接",
);

const statusTooltip = computed(() => {
  const parts: string[] = [];
  if (s.cfg.cloudMail) {
    parts.push(
      s.syncStatus.cloudDetail ||
        (s.syncStatus.cloudMode === "ws"
          ? "主力 WSS 实时推送"
          : "主力邮局已连接"),
    );
  }
  if (s.cfg.tempMail) {
    parts.push(
      s.cfg.tempPollSeconds > 0
        ? `临时 ${s.cfg.tempPollSeconds}s 轮询`
        : "临时仅手动刷新",
    );
  }
  if (s.cfg.dnd) parts.push("勿扰模式已开启");
  return parts.length ? `${parts.join(" · ")}（点击管理连接）` : "连接与设置";
});
</script>
<template>
  <header class="titlebar" data-tauri-drag-region>
    <button
      v-if="!s.onboarding"
      class="titlebar-menu"
      :class="{ active: s.sidebarOpen }"
      :title="s.sidebarOpen ? '收起导航栏' : '展开导航栏'"
      :aria-label="s.sidebarOpen ? '收起导航栏' : '展开导航栏'"
      @click="s.sidebarOpen = !s.sidebarOpen"
    >
      <Icon name="sidebar" :size="15" />
    </button>
    <div class="titlebar-brand" data-tauri-drag-region>
      <AppLogo :size="18" />
      <strong>MuxMail</strong>
    </div>
    <button
      class="titlebar-status"
      :title="statusTooltip"
      @click="openSettings('connections')"
    >
      <i
        class="status-dot"
        :class="{
          online: !hasError && !s.cfg.needsOnboarding,
          error: hasError,
        }"
      />
      <span>{{ status }}</span>
    </button>
    <div class="titlebar-drag" data-tauri-drag-region />
    <div class="titlebar-tools">
      <button
        v-if="!s.onboarding"
        class="titlebar-tool"
        :class="{ active: s.cfg.dnd }"
        :title="s.cfg.dnd ? '勿扰模式已开启（点击恢复通知）' : '开启勿扰模式'"
        :aria-label="s.cfg.dnd ? '关闭勿扰模式' : '开启勿扰模式'"
        @click="action(() => toggleDnd(!s.cfg.dnd))"
      >
        <Icon :name="s.cfg.dnd ? 'bell-off' : 'bell'" :size="14" />
      </button>
      <button
        class="titlebar-tool"
        :title="s.resolvedTheme === 'dark' ? '切换为浅色' : '切换为深色'"
        :aria-label="s.resolvedTheme === 'dark' ? '切换为浅色' : '切换为深色'"
        @click="toggleQuickTheme"
      >
        <Icon :name="s.resolvedTheme === 'dark' ? 'sun' : 'moon'" :size="14" />
      </button>
      <button
        class="titlebar-tool"
        :title="
          s.updateInfo?.hasUpdate ? '设置（发现新版本可更新）' : '打开设置'
        "
        aria-label="打开设置"
        @click="openSettings(s.updateInfo?.hasUpdate ? 'about' : undefined)"
      >
        <Icon name="settings" :size="14" />
        <i v-if="s.updateInfo?.hasUpdate" class="tool-badge-dot" />
      </button>
    </div>
    <span class="titlebar-sep" aria-hidden="true" />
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
