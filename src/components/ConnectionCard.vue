<script setup lang="ts">
import { ref, computed } from "vue";
import { isTauri } from "@tauri-apps/api/core";
import { api } from "../api/ipc";
import { ask, s, connectionChanged, notify } from "../stores/app";
import type { Source } from "../types/mail";
import Icon from "./Icon.vue";

const p = defineProps<{ source: Source; edit?: boolean; flat?: boolean }>();
const emit = defineEmits<{ done: [] }>();
const cloud = p.source === "cloud",
  current = () => (cloud ? s.cfg.cloudMail : s.cfg.tempMail);
const url = ref(current()?.url || ""),
  label = ref(current()?.label || (cloud ? "主力邮局" : "临时邮箱")),
  email = ref(s.cfg.cloudMail?.email || "");
const secret = ref(""),
  show = ref(false),
  busy = ref(false),
  message = ref(""),
  ok = ref(false);
const locked = computed(() => !!current() && !p.edit);

function normalizeInputUrl(raw: string): string {
  const clean = raw.trim().replace(/\/+$/, "");
  if (!clean) return "";
  if (/^https?:\/\//i.test(clean) || clean.includes("://")) return clean;
  return `https://${clean}`;
}

function onUrlBlur() {
  const normalized = normalizeInputUrl(url.value);
  if (normalized) url.value = normalized;
}

function parsedOrigin(value: string): string | null {
  try {
    return new URL(normalizeInputUrl(value)).origin;
  } catch {
    return null;
  }
}

async function connect() {
  if (!isTauri()) {
    message.value = "请在 MuxMail 桌面应用中连接邮局。";
    return;
  }
  url.value = normalizeInputUrl(url.value);
  const origin = parsedOrigin(url.value);
  if (
    !cloud &&
    s.cfg.tempMail &&
    origin !== null &&
    origin !== s.cfg.tempMail.url &&
    s.cfg.tempMail.mailboxes.length
  ) {
    ask("更换临时邮局实例将移除旧实例保存在本机的邮箱凭证。继续？", submit);
    return;
  }
  await submit();
}

async function submit() {
  busy.value = true;
  ok.value = false;
  message.value = "";
  try {
    if (cloud) {
      const accounts = await api.cloud(
        url.value,
        label.value.trim() || "主力邮局",
        email.value,
        secret.value,
      );
      message.value = `已连接 · 拉取到 ${accounts.length} 个主力地址`;
    } else {
      const site = await api.temp(
        url.value,
        label.value.trim() || "临时邮箱",
        secret.value,
      );
      message.value = `已连接 · ${site.domains.length} 个域名 · ${site.randomSubdomainDomains.length ? "支持" : "不支持"}随机子域`;
    }
    secret.value = "";
    ok.value = true;
    await connectionChanged();
    emit("done");
  } catch (e) {
    message.value = String(e);
  } finally {
    busy.value = false;
  }
}

function disconnect() {
  ask(
    cloud
      ? "断开主力邮局并移除登录令牌？"
      : "断开临时邮局并移除全部本地临时邮箱凭证？",
    async () => {
      await (cloud ? api.disconnectCloud() : api.disconnectTemp());
      secret.value = "";
      url.value = "";
      email.value = "";
      message.value = "";
      await connectionChanged();
      notify("连接已断开");
      emit("done");
    },
  );
}
</script>
<template>
  <form
    class="conn-form"
    :class="{ 'salt-card': !edit, 'conn-inline': edit }"
    @submit.prevent="connect"
  >
    <div v-if="!edit" class="conn-meta-row">
      <span class="conn-meta-title">
        {{ cloud ? "cloud-mail 实例" : "cloudflare_temp_email 实例" }}
      </span>
      <span v-if="current()" class="status-text good">已连接</span>
    </div>

    <fieldset class="salt-form-group" :disabled="locked || busy">
      <label class="salt-form-row">
        <span class="salt-form-label">实例地址</span>
        <input
          v-model.trim="url"
          class="salt-row-input"
          inputmode="url"
          required
          :placeholder="
            cloud
              ? 'mail.example.com（自动补全 https://）'
              : 'temp.example.com（自动补全 https://）'
          "
          @blur="onUrlBlur"
        />
      </label>

      <label class="salt-form-row">
        <span class="salt-form-label">显示名称</span>
        <input v-model="label" class="salt-row-input" maxlength="48" />
      </label>

      <label v-if="cloud" class="salt-form-row">
        <span class="salt-form-label">登录邮箱</span>
        <input
          v-model.trim="email"
          class="salt-row-input"
          type="email"
          required
          placeholder="admin@example.com"
          autocomplete="username"
        />
      </label>

      <label class="salt-form-row">
        <span class="salt-form-label">
          {{ cloud ? "登录密码" : "访问密码" }}
        </span>
        <span class="salt-row-secret">
          <input
            v-model="secret"
            class="salt-row-input"
            :type="show ? 'text' : 'password'"
            :required="cloud"
            :placeholder="
              edit && !cloud && s.cfg.tempMail?.hasSitePassword
                ? '已保存，重连时需重新输入'
                : cloud
                  ? '输入账号登录密码'
                  : '选填，未设置可留空'
            "
            autocomplete="off"
          />
          <button
            type="button"
            class="input-eye-inline"
            :aria-label="show ? '隐藏密码' : '显示密码'"
            @click="show = !show"
          >
            <Icon :name="show ? 'eye-off' : 'eye'" :size="14" />
          </button>
        </span>
      </label>
    </fieldset>

    <div class="conn-actions">
      <small
        role="status"
        class="conn-msg"
        :class="ok ? 'good' : 'error'"
      >
        {{ message }}
      </small>
      <div class="row">
        <button
          v-if="edit && current()"
          type="button"
          class="danger-btn"
          @click="disconnect"
        >
          断开
        </button>
        <button
          :class="locked ? 'connected-btn' : 'primary'"
          :disabled="busy || locked"
        >
          <Icon v-if="locked" name="check" :size="14" />
          <Icon v-else-if="busy" name="refresh" :size="14" class="spin" />
          <span>{{ busy ? "验证中…" : locked ? "已连接" : "测试并连接" }}</span>
        </button>
      </div>
    </div>
  </form>
</template>
