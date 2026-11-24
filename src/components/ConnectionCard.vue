<script setup lang="ts">
import { ref, computed } from "vue";
import { isTauri } from "@tauri-apps/api/core";
import { api } from "../api/ipc";
import { ask, s, connectionChanged, notify } from "../stores/app";
import type { Source } from "../types/mail";
const p = defineProps<{ source: Source; edit?: boolean }>();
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
function parsedOrigin(value: string): string | null {
  try {
    return new URL(value).origin;
  } catch {
    return null;
  }
}
async function connect() {
  if (!isTauri()) {
    message.value = "请在 MuxMail 桌面应用中连接邮局。";
    return;
  }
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
      message.value = `已连接 · ${accounts.length} 个主力地址`;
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
    },
  );
}
</script>
<template>
  <form class="card connection" @submit.prevent="connect">
    <small class="eyebrow">
      {{ cloud ? "CLOUD-MAIL" : "CLOUDFLARE TEMP EMAIL" }}
    </small>
    <h2>
      {{ cloud ? "主力邮局" : "临时邮箱" }}
      <small v-if="current()" class="good">● 已连接</small>
    </h2>
    <fieldset :disabled="locked || busy">
      <label>
        HTTPS 实例地址
        <input
          v-model.trim="url"
          inputmode="url"
          required
          :placeholder="
            cloud ? 'https://mail.example.com' : 'https://temp.example.com'
          "
        />
      </label>
      <label>
        显示名称
        <input v-model="label" maxlength="48" />
      </label>
      <label v-if="cloud">
        登录邮箱
        <input
          v-model.trim="email"
          type="email"
          required
          placeholder="you@example.com"
          autocomplete="username"
        />
      </label>
      <label>
        {{ cloud ? "登录密码" : "站点访问密码（选填）" }}
        <span class="inputrow">
          <input
            v-model="secret"
            :type="show ? 'text' : 'password'"
            :required="cloud"
            :placeholder="edit && !cloud && s.cfg.tempMail?.hasSitePassword
              ? '已保存密码，重连或修改时需重新输入'
              : undefined"
            autocomplete="off"
          />
          <button type="button" @click="show = !show">
            {{ show ? "隐藏" : "显示" }}
          </button>
        </span>
      </label>
    </fieldset>
    <div class="row">
      <button class="primary" :disabled="busy || locked">
        {{ busy ? "正在验证…" : locked ? "✓ 已连接" : "测试并连接" }}
      </button>
      <button
        type="button"
        v-if="edit && current()"
        class="danger"
        @click="disconnect"
      >
        断开
      </button>
    </div>
    <small role="status" :class="ok ? 'good' : 'error'">{{ message }}</small>
  </form>
</template>
