<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import { api } from "../api/ipc";
import { formatBytes } from "../mail-format";
import {
  APP_VERSION,
  s,
  action,
  ask,
  checkUpdate,
  clearLocalStarredAndUiPrefs,
  clearMailCache,
  connectionChanged,
  installUpdate,
  open,
  openGuide,
  prefs,
  refreshCacheStats,
  toggleDnd,
  type SettingsTab,
} from "../stores/app";
import type { Source, Theme } from "../types/mail";
import AppLogo from "./AppLogo.vue";
import ConnectionCard from "./ConnectionCard.vue";
import SaltSwitch from "./SaltSwitch.vue";
import Icon, { type IconName } from "./Icon.vue";

const navItems: [SettingsTab, string, IconName][] = [
  ["connections", "邮局连接", "mail"],
  ["sync", "通知与同步", "bell"],
  ["appearance", "外观与桌面", "monitor"],
  ["about", "数据与更新", "arrow-up-circle"],
];

const themes: [Theme, string, IconName][] = [
  ["system", "跟随系统", "monitor"],
  ["light", "浅色", "sun"],
  ["dark", "深色", "moon"],
];

const editing = ref<Source | "">("");

const settingsNav = ref<HTMLElement>();

function moveTab(step: number) {
  const next = (activeNavIdx.value + step + navItems.length) % navItems.length;
  s.settingsTab = navItems[next][0];
  const tabs = settingsNav.value?.querySelectorAll<HTMLButtonElement>(".settings-nav-btn");
  tabs?.[next]?.focus();
}

const activeNavIdx = computed(() =>
  Math.max(
    0,
    navItems.findIndex(([k]) => k === s.settingsTab),
  ),
);

const activeNavLabel = computed(() => navItems[activeNavIdx.value]?.[1] || "设置");

const activeThemeIdx = computed(() =>
  Math.max(
    0,
    themes.findIndex(([m]) => m === s.cfg.theme),
  ),
);

onMounted(() => {
  void refreshCacheStats();
  if (s.settingsEditTarget) {
    s.settingsTab = "connections";
    editing.value = s.settingsEditTarget;
    s.settingsEditTarget = "";
  }
});

watch(
  () => s.settingsEditTarget,
  (target) => {
    if (target) {
      s.settingsTab = "connections";
      editing.value = target;
      s.settingsEditTarget = "";
    }
  },
);

const pollOptions: [number, string][] = [
  [15, "15秒"],
  [30, "30秒"],
  [60, "60秒"],
  [0, "关闭"],
];

const activePollIdx = computed(() => {
  const idx = pollOptions.findIndex(([sec]) => sec === s.cfg.tempPollSeconds);
  return idx >= 0 ? idx : 1;
});

function clockHm(ms: number): string {
  if (!ms) return "";
  const d = new Date(ms);
  return `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
}

const cloudSyncLabel = computed(() => {
  if (!s.cfg.cloudMail) return { text: "主力未连接", cls: "muted" };
  const okAt = clockHm(s.syncStatus.cloudLastOkMs);
  if (s.syncStatus.cloudLastError) {
    return {
      text: `主力异常：${s.syncStatus.cloudLastError}${okAt ? `（上次成功 ${okAt}）` : ""}`,
      cls: "error",
    };
  }
  switch (s.syncStatus.cloudMode) {
    case "ws":
      return { text: `主力 WSS 实时推送${okAt ? `（${okAt}）` : ""}`, cls: "good" };
    case "poll":
      return { text: `主力 20s 增量轮询${okAt ? `（${okAt}）` : ""}`, cls: "" };
    case "auth_expired":
      return { text: "主力凭证已过期", cls: "error" };
    case "connecting":
      return { text: "主力正在连接…", cls: "muted" };
    default:
      return { text: "主力待机", cls: "muted" };
  }
});

const tempSyncLabel = computed(() => {
  if (!s.cfg.tempMail) return { text: "临时未连接", cls: "muted" };
  const okAt = clockHm(s.syncStatus.tempLastOkMs);
  if (s.syncStatus.tempLastError) {
    return {
      text: `临时异常：${s.syncStatus.tempLastError}${okAt ? `（上次成功 ${okAt}）` : ""}`,
      cls: "error",
    };
  }
  if (s.cfg.tempPollSeconds === 0 || s.syncStatus.tempMode === "disabled") {
    return { text: `临时仅手动刷新${okAt ? `（${okAt}）` : ""}`, cls: "" };
  }
  if (s.syncStatus.tempMode === "polling") {
    return {
      text: `临时 ${s.cfg.tempPollSeconds}s 后台轮询${okAt ? `（${okAt}）` : ""}`,
      cls: "good",
    };
  }
  return { text: "临时待机（无活跃邮箱）", cls: "muted" };
});

const updatePercent = computed(() => {
  const p = s.updateProgress;
  if (!p) return 0;
  if (p.stage === "verifying" || p.stage === "launching") return 100;
  if (!p.total) return 0;
  return Math.min(100, Math.round((p.downloaded / p.total) * 100));
});

function toggleEdit(src: Source) {
  editing.value = editing.value === src ? "" : src;
}

function clear() {
  ask(
    "清空本机所有配置、缓存与临时邮箱凭证？请先备份需要保留的凭证。",
    async () => {
      await api.clear();
      clearLocalStarredAndUiPrefs();
      await connectionChanged();
      s.settings = false;
    },
  );
}
</script>
<template>
  <div class="overlay" @click.self="s.settings = false">
    <section
      class="modal modal-settings"
      role="dialog"
      aria-modal="true"
      aria-label="设置"
    >
      <div class="settings-layout">
        <nav class="settings-nav" aria-label="设置分类">
          <div class="settings-nav-title">设置</div>
          <div
            ref="settingsNav"
            class="settings-nav-list"
            role="tablist"
            aria-orientation="vertical"
            @keydown.up.prevent="moveTab(-1)"
            @keydown.down.prevent="moveTab(1)"
            :style="{ '--nav-idx': activeNavIdx }"
          >
            <span class="settings-nav-indicator" aria-hidden="true" />
            <button
              v-for="[key, label, icon] in navItems"
              :key="key"
              type="button"
              role="tab"
              :tabindex="s.settingsTab === key ? 0 : -1"
              class="settings-nav-btn"
              :class="{ active: s.settingsTab === key }"
              :aria-selected="s.settingsTab === key"
              @click="s.settingsTab = key"
            >
              <span class="settings-symbol" :class="key">
                <Icon :name="icon" :size="13" />
              </span>
              <span>{{ label }}</span>
              <i
                v-if="key === 'about' && s.updateInfo?.hasUpdate"
                class="settings-nav-dot"
              />
            </button>
          </div>

          <div class="settings-nav-foot">
            <strong>MuxMail</strong>
            <span>v{{ APP_VERSION }} · 本地零遥测</span>
          </div>
        </nav>

        <div class="settings-main">
          <header class="settings-head">
            <h2>{{ activeNavLabel }}</h2>
            <button
              type="button"
              class="mac-tb-btn"
              aria-label="关闭设置"
              @click="s.settings = false"
            >
              <Icon name="close" :size="15" />
            </button>
          </header>

          <div :key="s.settingsTab" class="settings-body scroll">
          <!-- Tab 1: Connections -->
          <div
            v-if="s.settingsTab === 'connections'"
            key="connections"
            class="settings-pane tab-pane-enter"
          >
            <section class="drawer-section">
              <div class="row spread" style="padding: 0 4px">
                <span class="drawer-section-title" style="padding: 0">
                  邮局连接
                </span>
                <button
                  type="button"
                  class="ghost settings-guide-link"
                  @click="
                    s.settings = false;
                    openGuide('start');
                  "
                >
                  <Icon name="book" :size="12" />
                  <span>如何自建域名邮局？</span>
                </button>
              </div>

              <div class="salt-group">
                <div class="salt-group-item">
                  <div class="salt-group-item-copy">
                    <strong>
                      {{ s.cfg.cloudMail?.label || "主力邮局" }}
                      <span v-if="s.cfg.cloudMail" class="inline-state good">
                        已连接
                      </span>
                      <span v-else class="inline-state muted">未连接</span>
                    </strong>
                    <small class="truncate">
                      {{
                        s.cfg.cloudMail
                          ? `${s.cfg.cloudMail.email} · ${s.cfg.cloudMail.url}`
                          : "maillab/cloud-mail 自建实例"
                      }}
                    </small>
                  </div>
                  <button type="button" @click="toggleEdit('cloud')">
                    <span>
                      {{
                        editing === "cloud"
                          ? "收起"
                          : s.cfg.cloudMail
                            ? "编辑"
                            : "配置"
                      }}
                    </span>
                    <Icon
                      name="chevron-down"
                      :size="13"
                      :style="{
                        transform:
                          editing === 'cloud' ? 'rotate(180deg)' : undefined,
                        transition: 'transform 0.24s var(--ease-spring)',
                      }"
                    />
                  </button>
                </div>
                <div class="accordion" :class="{ open: editing === 'cloud' }">
                  <div class="accordion-inner">
                    <ConnectionCard
                      v-if="editing === 'cloud'"
                      source="cloud"
                      edit
                      @done="editing = ''"
                    />
                  </div>
                </div>

                <div class="salt-group-item">
                  <div class="salt-group-item-copy">
                    <strong>
                      {{ s.cfg.tempMail?.label || "临时邮箱" }}
                      <span v-if="s.cfg.tempMail" class="inline-state good">
                        已连接
                      </span>
                      <span v-else class="inline-state muted">未连接</span>
                    </strong>
                    <small class="truncate">
                      {{
                        s.cfg.tempMail
                          ? `${s.cfg.tempMail.url} · ${s.cfg.tempMail.domains.length} 个域名`
                          : "cloudflare_temp_email 自建实例"
                      }}
                    </small>
                  </div>
                  <button type="button" @click="toggleEdit('temp')">
                    <span>
                      {{
                        editing === "temp"
                          ? "收起"
                          : s.cfg.tempMail
                            ? "编辑"
                            : "配置"
                      }}
                    </span>
                    <Icon
                      name="chevron-down"
                      :size="13"
                      :style="{
                        transform:
                          editing === 'temp' ? 'rotate(180deg)' : undefined,
                        transition: 'transform 0.24s var(--ease-spring)',
                      }"
                    />
                  </button>
                </div>
                <div class="accordion" :class="{ open: editing === 'temp' }">
                  <div class="accordion-inner">
                    <ConnectionCard
                      v-if="editing === 'temp'"
                      source="temp"
                      edit
                      @done="editing = ''"
                    />
                  </div>
                </div>
              </div>
            </section>
          </div>

          <!-- Tab 2: Sync & Notifications -->
          <div
            v-else-if="s.settingsTab === 'sync'"
            key="sync"
            class="settings-pane tab-pane-enter"
          >
            <section class="drawer-section">
              <span class="drawer-section-title">通知与实时同步</span>
              <div class="salt-group">
                <div class="salt-group-item">
                  <div class="salt-group-item-copy">
                    <strong>后台同步引擎</strong>
                    <small>
                      <span :class="cloudSyncLabel.cls">{{
                        cloudSyncLabel.text
                      }}</span>
                      <span> · </span>
                      <span :class="tempSyncLabel.cls">{{
                        tempSyncLabel.text
                      }}</span>
                    </small>
                  </div>
                  <span
                    class="sync-state-tag"
                    :class="{
                      good: s.syncStatus.cloudMode === 'ws',
                      error: s.syncStatus.cloudMode === 'auth_expired',
                    }"
                  >
                    {{
                      s.syncStatus.cloudMode === "ws"
                        ? "WSS 实时"
                        : s.syncStatus.cloudMode === "poll"
                          ? "增量轮询"
                          : s.syncStatus.cloudMode === "auth_expired"
                            ? "需重连"
                            : "待机"
                    }}
                  </span>
                </div>

                <div class="salt-group-item">
                  <div class="salt-group-item-copy">
                    <strong>勿扰模式</strong>
                    <small>
                      开启后暂停桌面新邮件弹窗，托盘右键与顶栏均可一键切换
                    </small>
                  </div>
                  <SaltSwitch
                    :model-value="s.cfg.dnd"
                    label="勿扰模式"
                    @update:model-value="(v) => action(() => toggleDnd(v))"
                  />
                </div>

                <div class="salt-group-item">
                  <div class="salt-group-item-copy">
                    <strong>在桌面通知中显示邮件详情</strong>
                    <small>
                      默认关闭（仅提示来源与数量），避免锁屏或录屏时泄露发件人、主题与验证码
                    </small>
                  </div>
                  <SaltSwitch
                    :model-value="s.cfg.showNotificationDetails"
                    label="在桌面通知中显示邮件详情"
                    @update:model-value="
                      (v) =>
                        action(() => prefs({ showNotificationDetails: v }))
                    "
                  />
                </div>

                <div class="salt-group-item">
                  <div class="salt-group-item-copy">
                    <strong>临时邮箱轮询频率</strong>
                    <small>后台自动检查临时邮箱新验证码的间隔</small>
                  </div>
                  <div
                    class="mini-pills sliding poll-pills"
                    role="radiogroup"
                    aria-label="临时邮箱轮询频率"
                    :style="{ '--seg-count': 4, '--seg-idx': activePollIdx }"
                  >
                    <span class="seg-slider" aria-hidden="true" />
                    <button
                      v-for="[sec, label] in pollOptions"
                      :key="sec"
                      type="button"
                      role="radio"
                      class="mini-pill"
                      :class="{ active: s.cfg.tempPollSeconds === sec }"
                      :aria-checked="s.cfg.tempPollSeconds === sec"
                      @click="action(() => prefs({ tempPollSeconds: sec }))"
                    >
                      {{ label }}
                    </button>
                  </div>
                </div>
              </div>
            </section>
          </div>

          <!-- Tab 3: Appearance & Desktop -->
          <div
            v-else-if="s.settingsTab === 'appearance'"
            key="appearance"
            class="settings-pane tab-pane-enter"
          >
            <section class="drawer-section">
              <span class="drawer-section-title">外观主题</span>
              <div class="salt-group">
                <div class="salt-group-item">
                  <div class="salt-group-item-copy">
                    <strong>界面配色</strong>
                    <small>支持明暗三态无缝切换，或跟随 Windows 系统主题</small>
                  </div>
                  <div
                    class="mini-pills sliding"
                    role="radiogroup"
                    aria-label="界面配色"
                    :style="{ '--seg-count': 3, '--seg-idx': activeThemeIdx }"
                  >
                    <span class="seg-slider" aria-hidden="true" />
                    <button
                      v-for="[mode, label, icon] in themes"
                      :key="mode"
                      type="button"
                      role="radio"
                      class="mini-pill"
                      :class="{ active: s.cfg.theme === mode }"
                      :aria-checked="s.cfg.theme === mode"
                      @click="action(() => prefs({ theme: mode }))"
                    >
                      <Icon :name="icon" :size="12" />
                      <span>{{ label }}</span>
                    </button>
                  </div>
                </div>
              </div>
            </section>

            <section class="drawer-section">
              <span class="drawer-section-title">桌面行为与隐私</span>
              <div class="salt-group">
                <div class="salt-group-item">
                  <div class="salt-group-item-copy">
                    <strong>关闭窗口时隐藏到系统托盘</strong>
                    <small>点击关闭按钮后驻留托盘，左键单击随时唤起</small>
                  </div>
                  <SaltSwitch
                    :model-value="s.cfg.closeToTray"
                    label="关闭窗口时隐藏到系统托盘"
                    @update:model-value="
                      (v) => action(() => prefs({ closeToTray: v }))
                    "
                  />
                </div>

                <div class="salt-group-item">
                  <div class="salt-group-item-copy">
                    <strong>开机自动启动</strong>
                    <small>
                      登录系统时自动在后台托盘运行，及时接收新邮件与验证码
                    </small>
                  </div>
                  <SaltSwitch
                    :model-value="s.cfg.autostart"
                    label="开机自动启动"
                    @update:model-value="
                      (v) => action(() => prefs({ autostart: v }))
                    "
                  />
                </div>

                <div class="salt-group-item">
                  <div class="salt-group-item-copy">
                    <strong>全局快捷键 (Alt+M)</strong>
                    <small>
                      随时在任意窗口唤起或隐藏 MuxMail
                      <span
                        v-if="
                          s.cfg.globalShortcutEnabled &&
                          !s.syncStatus.shortcutRegistered
                        "
                        class="error"
                      >
                        · 快捷键可能被其他应用占用
                      </span>
                    </small>
                  </div>
                  <SaltSwitch
                    :model-value="s.cfg.globalShortcutEnabled"
                    label="全局快捷键 Alt+M"
                    @update:model-value="
                      (v) => action(() => prefs({ globalShortcutEnabled: v }))
                    "
                  />
                </div>

                <div class="salt-group-item">
                  <div class="salt-group-item-copy">
                    <strong>默认拦截外部追踪图片</strong>
                    <small>
                      读信时阻止远程图片请求泄露 IP，可在单封邮件按需放行
                    </small>
                  </div>
                  <SaltSwitch
                    :model-value="s.cfg.blockRemoteImages"
                    label="默认拦截外部追踪图片"
                    @update:model-value="
                      (v) => action(() => prefs({ blockRemoteImages: v }))
                    "
                  />
                </div>
              </div>
            </section>
          </div>

          <!-- Tab 4: Data & Updates -->
          <div
            v-else
            key="about"
            class="settings-pane tab-pane-enter"
          >
            <section class="drawer-section">
              <span class="drawer-section-title">关于与更新</span>
              <div class="salt-group">
                <div class="salt-group-item about-head-row">
                  <div class="row" style="gap: 11px; flex: 1; min-width: 180px">
                    <AppLogo :size="34" />
                    <div class="salt-group-item-copy">
                      <strong>MuxMail v{{ APP_VERSION }}</strong>
                      <small>
                        MIT 开源 · 仅手动点击时检查 GitHub Releases
                      </small>
                    </div>
                  </div>
                  <div class="row" style="flex: none; gap: 6px">
                    <button
                      type="button"
                      @click="
                        s.settings = false;
                        openGuide('start');
                      "
                    >
                      <Icon name="book" :size="14" />
                      <span>指南</span>
                    </button>
                    <button
                      type="button"
                      class="tonal"
                      :disabled="s.checkingUpdate || s.installingUpdate"
                      @click="checkUpdate()"
                    >
                      <Icon
                        :name="s.checkingUpdate ? 'refresh' : 'arrow-up-circle'"
                        :size="14"
                        :class="{ spin: s.checkingUpdate }"
                      />
                      <span>{{
                        s.checkingUpdate ? "检查中…" : "检查更新"
                      }}</span>
                    </button>
                  </div>
                </div>

                <Transition name="slide-down">
                  <div
                    v-if="s.updateInfo || s.updateError"
                    class="salt-group-item update-panel"
                  >
                    <p
                      v-if="s.updateError"
                      class="error"
                      style="font-size: var(--text-control)"
                    >
                      {{ s.updateError }}
                    </p>

                    <template v-else-if="s.updateInfo?.hasUpdate">
                      <div class="update-head">
                        <div class="row" style="gap: 6px; min-width: 0; flex-wrap: wrap">
                          <strong class="update-title">
                            发现新版本 v{{ s.updateInfo.latestVersion }}
                          </strong>
                          <span
                            v-if="s.updateInfo.installerSize"
                            class="update-size-chip tabular"
                          >
                            {{ formatBytes(s.updateInfo.installerSize) }}
                          </span>
                        </div>
                        <button
                          type="button"
                          class="ghost update-rel-btn"
                          @click="open(s.updateInfo.releaseUrl)"
                        >
                          <span>Release</span>
                          <Icon name="external" :size="12" />
                        </button>
                      </div>

                      <small class="update-desc">
                        <template v-if="s.updateInfo.signatureVerified">
                          已通过发布者 Ed25519 签名与 SHA-256 双重校验，点击后自动无损原地升级并重启
                        </template>
                        <template
                          v-else-if="s.updateInfo.publisherKeyEmbedded"
                        >
                          当前 Release 缺少有效的发布者独立签名，已拦截自动安装，请前往发布页人工核验
                        </template>
                        <template v-else-if="!s.updateInfo.verifiedDownloadReady">
                          当前 Release 缺少可校验的 Windows x64 安装包或 SHA256SUMS.txt，请前往 Release 页面手动下载
                        </template>
                        <template v-else>
                          SHA-256 完整性校验后自动无损原地升级并重启（当前构建未内置独立发布者公钥）
                        </template>
                      </small>

                      <div v-if="s.updateProgress" class="update-progress-wrap">
                        <div class="row spread">
                          <small class="muted">{{
                            s.updateProgress.message
                          }}</small>
                          <small class="muted tabular">
                            {{
                              s.updateProgress.total
                                ? `${updatePercent}% · ${formatBytes(s.updateProgress.downloaded)} / ${formatBytes(s.updateProgress.total)}`
                                : ""
                            }}
                          </small>
                        </div>
                        <div class="progress-track">
                          <div
                            class="progress-fill"
                            :style="{ width: `${updatePercent}%` }"
                          />
                        </div>
                      </div>

                      <pre
                        v-if="s.updateInfo.notes"
                        class="update-notes scroll"
                        >{{ s.updateInfo.notes.replace(/\*\*/g, "") }}</pre
                      >

                      <div
                        v-if="s.updateInfo.verifiedDownloadReady"
                        class="update-actions"
                      >
                        <button
                          type="button"
                          class="primary"
                          :disabled="s.installingUpdate"
                          @click="installUpdate"
                        >
                          <Icon
                            :name="
                              s.installingUpdate ? 'refresh' : 'download'
                            "
                            :size="14"
                            :class="{ spin: s.installingUpdate }"
                          />
                          <span>
                            {{
                              s.installingUpdate
                                ? "更新中…"
                                : "一键下载并安装"
                            }}
                          </span>
                        </button>
                      </div>
                    </template>

                    <div
                      v-else-if="s.updateInfo"
                      class="row spread"
                      style="width: 100%"
                    >
                      <span class="row" style="gap: 7px; font-size: var(--text-control)">
                        <Icon name="check-circle" :size="15" class="good" />
                        <span>
                          当前 v{{ s.updateInfo.currentVersion }} 已是最新版本
                        </span>
                      </span>
                      <button
                        type="button"
                        class="ghost"
                        @click="open(s.updateInfo.releaseUrl)"
                      >
                        <span>查看发布页</span>
                        <Icon name="external" :size="12" />
                      </button>
                    </div>
                  </div>
                </Transition>
              </div>
            </section>

            <section class="drawer-section">
              <span class="drawer-section-title">本地数据与离线缓存</span>
              <div class="salt-group">
                <div class="salt-group-item">
                  <div class="salt-group-item-copy">
                    <strong>本地离线邮件缓存</strong>
                    <small>
                      {{
                        s.cacheCount
                          ? `已缓存 ${s.cacheCount} 封邮件（${formatBytes(s.cacheBytes)}），按实例与身份隔离存储`
                          : "暂无缓存，拉取收件箱后自动建立（上限 200 封）"
                      }}
                    </small>
                  </div>
                  <button
                    type="button"
                    :disabled="!s.cacheCount"
                    @click="action(clearMailCache)"
                  >
                    清除缓存
                  </button>
                </div>
                <div class="salt-group-item">
                  <div class="salt-group-item-copy">
                    <strong>临时邮箱仅本次会话缓存</strong>
                    <small>
                      开启后临时邮箱邮件与验证码仅保留在内存中，退出后不落盘保存
                    </small>
                  </div>
                  <SaltSwitch
                    :model-value="s.cfg.tempSessionOnlyCache"
                    label="临时邮箱仅本次会话缓存"
                    @update:model-value="
                      (v) => action(() => prefs({ tempSessionOnlyCache: v }))
                    "
                  />
                </div>
                <div
                  class="salt-group-item"
                  style="flex-direction: column; align-items: stretch; gap: 8px"
                >
                  <div class="salt-group-item-copy">
                    <strong>本地配置文件</strong>
                    <small>
                      {{
                        s.cfg.secretsProtected
                          ? "敏感凭证（主力令牌、临时站点密码、邮箱 JWT）已通过 Windows DPAPI 当前用户加密保护，普通偏好以 JSON 存储在本地，零遥测。"
                          : "所有配置与凭证仅保存在本机（当前环境未启用 Windows DPAPI 加密，请妥善保护系统账户），零遥测。"
                      }}
                    </small>
                  </div>
                  <code class="path-box">
                    {{ s.cfg.configPath || "桌面端显示实际路径" }}
                  </code>
                </div>
                <div class="salt-group-item">
                  <div class="salt-group-item-copy">
                    <strong>清空本机所有数据</strong>
                    <small>移除全部邮局连接、缓存与临时邮箱凭证并回到引导页</small>
                  </div>
                  <button type="button" class="danger-btn" @click="clear">
                    清空数据
                  </button>
                </div>
              </div>
            </section>
          </div>
          </div>
        </div>
      </div>
    </section>
  </div>
</template>
