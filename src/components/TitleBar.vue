<script setup lang="ts">
import { computed, onMounted, onBeforeUnmount, ref } from "vue";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { isTauri } from "@tauri-apps/api/core";
import {
  action,
  openGuide,
  openSettings,
  s,
  toggleDnd,
  toggleQuickTheme,
} from "../stores/app";
import AppLogo from "./AppLogo.vue";
import Icon from "./Icon.vue";

const props = defineProps<{
  embedded?: boolean;
  inertTools?: boolean;
}>();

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

function clockHm(ms: number): string {
  if (!ms) return "";
  const d = new Date(ms);
  return `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
}

const hasError = computed(
  () =>
    s.errors.length > 0 ||
    s.syncStatus.cloudMode === "auth_expired" ||
    s.syncStatus.tempMode === "auth_expired" ||
    Boolean(s.cfg.cloudDecryptError) ||
    Boolean(s.cfg.tempDecryptError) ||
    Boolean(s.syncStatus.cloudLastError) ||
    Boolean(s.syncStatus.tempLastError),
);

const isConnecting = computed(
  () => !s.cfg.needsOnboarding && !s.initialSyncDone && !hasError.value,
);

const isOnline = computed(
  () =>
    !hasError.value &&
    !s.cfg.needsOnboarding &&
    s.initialSyncDone &&
    !s.usingCache,
);

const showStatusLabel = computed(
  () => hasError.value || isConnecting.value || s.usingCache,
);

const status = computed(() =>
  s.syncStatus.cloudMode === "auth_expired"
    ? "凭证过期"
    : hasError.value
      ? "连接异常"
      : isConnecting.value
        ? "连接中…"
        : s.usingCache
          ? "离线缓存"
          : s.cfg.cloudMail && s.cfg.tempMail
            ? "双邮局在线"
            : s.cfg.cloudMail
              ? s.cfg.cloudMail.label || "主力邮局"
              : s.cfg.tempMail
                ? s.cfg.tempMail.label || "临时邮箱"
                : "未连接",
);

const statusTooltip = computed(() => {
  const parts: string[] = [];
  if (s.cfg.cloudMail) {
    if (s.cfg.cloudDecryptError) {
      parts.push(`主力凭证异常：${s.cfg.cloudDecryptError}`);
    } else if (s.syncStatus.cloudLastError) {
      const okAt = clockHm(s.syncStatus.cloudLastOkMs);
      const retryAt = clockHm(s.syncStatus.cloudNextRetryMs);
      parts.push(
        `主力异常：${s.syncStatus.cloudLastError}${okAt ? `（上次取信 ${okAt}）` : ""}${retryAt ? ` · ${retryAt} 后重试` : ""}`,
      );
    } else if (!s.initialSyncDone) {
      parts.push("主力正在连接…");
    } else {
      const okAt = clockHm(s.syncStatus.cloudLastOkMs);
      const wsAt = clockHm(s.syncStatus.cloudWsAliveMs);
      const mode =
        s.syncStatus.cloudDetail ||
        (s.syncStatus.cloudMode === "ws"
          ? "主力 WSS 实时推送"
          : "主力邮局已连接");
      const meta = [okAt ? `取信 ${okAt}` : "", wsAt ? `心跳 ${wsAt}` : ""]
        .filter(Boolean)
        .join(" / ");
      parts.push(meta ? `${mode}（${meta}）` : mode);
    }
  }
  if (s.cfg.tempMail) {
    if (s.cfg.tempDecryptError) {
      parts.push(`临时凭证异常：${s.cfg.tempDecryptError}`);
    } else if (s.syncStatus.tempLastError) {
      const okAt = clockHm(s.syncStatus.tempLastOkMs);
      const retryAt = clockHm(s.syncStatus.tempNextRetryMs);
      parts.push(
        `临时异常：${s.syncStatus.tempLastError}${okAt ? `（上次取信 ${okAt}）` : ""}${retryAt ? ` · ${retryAt} 后重试` : ""}`,
      );
    } else if (!s.initialSyncDone) {
      parts.push("临时正在连接…");
    } else {
      const okAt = clockHm(s.syncStatus.tempLastOkMs);
      const mode =
        s.cfg.tempPollSeconds > 0
          ? `临时 ${s.cfg.tempPollSeconds}s 轮询`
          : "临时仅手动刷新";
      parts.push(okAt ? `${mode}（取信 ${okAt}）` : mode);
    }
  }
  if (s.cfg.dnd) parts.push("勿扰模式已开启");
  return parts.length ? `${parts.join(" · ")}（点击管理连接）` : "连接与设置";
});
</script>
<template>
  <!-- Embedded mode: trailing status + utilities + Windows chrome inside the unified 52px toolbar -->
  <div v-if="props.embedded" class="chrome-trailing">
    <div class="titlebar-tools" :inert="props.inertTools">
      <button
        type="button"
        class="titlebar-led"
        :class="{ compact: !showStatusLabel, 'has-error': hasError }"
        :title="statusTooltip"
        :aria-label="status"
        @click="openSettings('connections')"
      >
        <i
          class="status-dot"
          :class="{
            online: isOnline,
            error: hasError,
          }"
        />
        <span v-if="showStatusLabel" class="truncate">{{ status }}</span>
      </button>
      <button
        type="button"
        class="mac-tb-btn"
        :class="{ active: s.cfg.dnd }"
        :title="s.cfg.dnd ? '勿扰模式已开启（点击恢复通知）' : '开启勿扰模式'"
        :aria-label="s.cfg.dnd ? '关闭勿扰模式' : '开启勿扰模式'"
        @click="action(() => toggleDnd(!s.cfg.dnd))"
      >
        <Icon :name="s.cfg.dnd ? 'bell-off' : 'bell'" :size="15" />
      </button>
      <button
        type="button"
        class="mac-tb-btn"
        :title="s.resolvedTheme === 'dark' ? '切换为浅色' : '切换为深色'"
        :aria-label="s.resolvedTheme === 'dark' ? '切换为浅色' : '切换为深色'"
        @click="toggleQuickTheme"
      >
        <Icon :name="s.resolvedTheme === 'dark' ? 'sun' : 'moon'" :size="15" />
      </button>
    </div>
    <span class="titlebar-sep" aria-hidden="true" />
    <div class="win-controls">
      <button
        type="button"
        class="win-btn"
        aria-label="最小化"
        @click="win && action(() => win!.minimize())"
      >
        <Icon name="minimize" :size="13" />
      </button>
      <button
        type="button"
        class="win-btn"
        :aria-label="maximized ? '还原' : '最大化'"
        @click="win && action(() => win!.toggleMaximize())"
      >
        <Icon :name="maximized ? 'restore' : 'maximize'" :size="12" />
      </button>
      <button
        type="button"
        class="win-btn close"
        aria-label="关闭"
        @click="win && action(() => win!.close())"
      >
        <Icon name="close" :size="13" />
      </button>
    </div>
  </div>

  <!-- Standalone mode: minimal 52px frameless bar for Onboarding / Loading -->
  <header v-else class="titlebar" data-tauri-drag-region>
    <div class="titlebar-brand" data-tauri-drag-region>
      <AppLogo :size="20" />
      <strong>MuxMail</strong>
    </div>
    <div class="titlebar-drag" data-tauri-drag-region />
    <div class="titlebar-tools">
      <button
        type="button"
        class="mac-tb-btn"
        :title="s.resolvedTheme === 'dark' ? '切换为浅色' : '切换为深色'"
        :aria-label="s.resolvedTheme === 'dark' ? '切换为浅色' : '切换为深色'"
        @click="toggleQuickTheme"
      >
        <Icon :name="s.resolvedTheme === 'dark' ? 'sun' : 'moon'" :size="15" />
      </button>
      <button
        type="button"
        class="mac-tb-btn"
        title="使用与自建指南"
        aria-label="使用与自建指南"
        @click="openGuide('start')"
      >
        <Icon name="book" :size="15" />
      </button>
    </div>
    <span class="titlebar-sep" aria-hidden="true" />
    <div class="win-controls">
      <button
        type="button"
        class="win-btn"
        aria-label="最小化"
        @click="win && action(() => win!.minimize())"
      >
        <Icon name="minimize" :size="13" />
      </button>
      <button
        type="button"
        class="win-btn"
        :aria-label="maximized ? '还原' : '最大化'"
        @click="win && action(() => win!.toggleMaximize())"
      >
        <Icon :name="maximized ? 'restore' : 'maximize'" :size="12" />
      </button>
      <button
        type="button"
        class="win-btn close"
        aria-label="关闭"
        @click="win && action(() => win!.close())"
      >
        <Icon name="close" :size="13" />
      </button>
    </div>
  </header>
</template>
