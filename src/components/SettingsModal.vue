<script setup lang="ts">
import { computed, ref } from "vue";
import { api } from "../api/ipc";
import {
  s,
  action,
  ask,
  prefs,
  toggleDnd,
  connectionChanged,
} from "../stores/app";
import type { Source } from "../types/mail";
import ConnectionCard from "./ConnectionCard.vue";
import SaltSwitch from "./SaltSwitch.vue";
import Icon from "./Icon.vue";

const editing = ref<Source | "">("");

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

const cloudSyncLabel = computed(() => {
  if (!s.cfg.cloudMail) return { text: "主力未连接", cls: "muted" };
  switch (s.syncStatus.cloudMode) {
    case "ws":
      return { text: "主力 WSS 实时推送", cls: "good" };
    case "poll":
      return { text: "主力 20s 增量轮询", cls: "" };
    case "auth_expired":
      return { text: "主力凭证已过期", cls: "error" };
    case "connecting":
      return { text: "主力正在连接…", cls: "muted" };
    default:
      return { text: "主力待机", cls: "muted" };
  }
});

const tempSyncLabel = computed(() => {
  if (!s.cfg.tempMail) return "临时未连接";
  if (s.cfg.tempPollSeconds === 0 || s.syncStatus.tempMode === "disabled") {
    return "临时仅手动刷新";
  }
  if (s.syncStatus.tempMode === "polling") {
    return `临时 ${s.cfg.tempPollSeconds}s 后台轮询`;
  }
  return "临时待机（无活跃邮箱）";
});

function toggleEdit(src: Source) {
  editing.value = editing.value === src ? "" : src;
}

function clear() {
  ask("清空本机所有配置与临时邮箱凭证？请先备份需要保留的凭证。", async () => {
    await api.clear();
    await connectionChanged();
    s.settings = false;
    s.drawer = false;
  });
}
</script>
<template>
  <div class="overlay" @click.self="s.settings = false">
    <section
      class="modal modal-settings scroll"
      role="dialog"
      aria-modal="true"
      aria-label="设置"
    >
      <header class="modal-head">
        <h2>设置</h2>
        <button
          type="button"
          class="icon-btn"
          aria-label="关闭设置"
          @click="s.settings = false"
        >
          <Icon name="close" :size="16" />
        </button>
      </header>

      <section class="drawer-section">
        <span class="drawer-section-title">邮局连接</span>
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
                  transform: editing === 'cloud' ? 'rotate(180deg)' : undefined,
                  transition: 'transform 0.16s ease',
                }"
              />
            </button>
          </div>
          <Transition name="slide-down">
            <div v-if="editing === 'cloud'" class="settings-expand">
              <ConnectionCard source="cloud" edit @done="editing = ''" />
            </div>
          </Transition>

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
                  transform: editing === 'temp' ? 'rotate(180deg)' : undefined,
                  transition: 'transform 0.16s ease',
                }"
              />
            </button>
          </div>
          <Transition name="slide-down">
            <div v-if="editing === 'temp'" class="settings-expand">
              <ConnectionCard source="temp" edit @done="editing = ''" />
            </div>
          </Transition>
        </div>
      </section>

      <section class="drawer-section">
        <span class="drawer-section-title">通知与实时同步</span>
        <div class="salt-group">
          <div class="salt-group-item">
            <div class="salt-group-item-copy">
              <strong>后台同步引擎</strong>
              <small>
                <span :class="cloudSyncLabel.cls">{{ cloudSyncLabel.text }}</span>
                <span> · {{ tempSyncLabel }}</span>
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
              <small>开启后暂停桌面新邮件弹窗，托盘右键与顶栏均可一键切换</small>
            </div>
            <SaltSwitch
              :model-value="s.cfg.dnd"
              label="勿扰模式"
              @update:model-value="(v) => action(() => toggleDnd(v))"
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

      <section class="drawer-section">
        <span class="drawer-section-title">桌面与隐私</span>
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
              <small>登录系统时自动在后台托盘运行，及时接收新邮件与验证码</small>
            </div>
            <SaltSwitch
              :model-value="s.cfg.autostart"
              label="开机自动启动"
              @update:model-value="(v) => action(() => prefs({ autostart: v }))"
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
              <small>读信时阻止远程图片请求泄露 IP，可在单封邮件按需放行</small>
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

      <section class="drawer-section">
        <span class="drawer-section-title">本地数据</span>
        <div class="salt-group">
          <div
            class="salt-group-item"
            style="flex-direction: column; align-items: stretch; gap: 8px"
          >
            <div class="salt-group-item-copy">
              <strong>本地配置文件</strong>
              <small>
                所有配置与凭证仅保存在本机（未加密明文 JSON，请妥善保护系统账户），零遥测。
              </small>
            </div>
            <code class="path-box">
              {{ s.cfg.configPath || "桌面端显示实际路径" }}
            </code>
          </div>
          <div class="salt-group-item">
            <div class="salt-group-item-copy">
              <strong>清空本机所有数据</strong>
              <small>移除全部邮局连接与临时邮箱凭证并回到引导页</small>
            </div>
            <button type="button" class="danger-btn" @click="clear">
              清空数据
            </button>
          </div>
        </div>
      </section>
    </section>
  </div>
</template>
