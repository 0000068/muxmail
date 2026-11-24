<script setup lang="ts">
import {
  action,
  copy,
  copyJwt,
  destroy,
  filter,
  makeBox,
  open,
  prefs,
  s,
} from "../stores/app";
import type { Theme } from "../types/mail";
const themes: [Theme, string][] = [
  ["system", "跟随系统"],
  ["light", "浅色"],
  ["dark", "深色"],
];
function settings() {
  s.drawer = false;
  s.settings = true;
}
</script>
<template>
  <div class="scrim" @click.self="s.drawer = false">
    <aside class="drawer scroll" aria-label="导航抽屉">
      <div class="row spread">
        <h2>MuxMail</h2>
        <button aria-label="收起菜单" @click="s.drawer = false">×</button>
      </div>
      <p class="pill">纯本地 · 零遥测</p>
      <h3>{{ s.cfg.cloudMail?.label || "主力邮局" }}</h3>
      <button v-if="s.cfg.cloudMail" @click="filter('cloud')">
        全部主力地址
      </button>
      <button v-else @click="settings">去配置 →</button>
      <button
        class="drawer-item mono"
        v-for="a in s.accounts"
        :key="a.accountId"
        @click="filter('cloud', a.accountId)"
      >
        {{ a.email }}
      </button>
      <h3>本地临时邮箱（{{ s.cfg.tempMail?.mailboxes.length || 0 }}）</h3>
      <template v-if="s.cfg.tempMail">
        <article
          class="card mailbox"
          v-for="b in s.cfg.tempMail.mailboxes"
          :key="b.address"
        >
          <button class="mono" @click="filter('temp', null, b.address)">
            {{ b.address }}
          </button>
          <small v-if="b.invalid" class="error">凭证已失效</small>
          <div class="row">
            <button @click="copy(b.address)">复制地址</button>
            <button @click="copyJwt(b.address)">复制凭证</button>
            <button class="danger" @click="destroy(b.address)">销毁</button>
          </div>
        </article>
        <div class="row">
          <button
            :disabled="s.busy || !s.cfg.tempMail.enableUserCreateEmail"
            @click="makeBox()"
          >
            ＋ 新建邮箱
          </button>
          <button
            @click="
              s.drawer = false;
              s.boxDialog = 'import';
            "
          >
            导入凭证
          </button>
        </div>
      </template>
      <button v-else @click="settings">去配置 →</button>
      <h3>外观与工具</h3>
      <div class="segments">
        <button
          v-for="[mode, label] in themes"
          :key="mode"
          :class="{ active: s.cfg.theme === mode }"
          @click="action(() => prefs({ theme: mode }))"
        >
          {{ label }}
        </button>
      </div>
      <button class="drawer-item" @click="settings">⚙ 设置</button>
      <button
        v-if="s.cfg.cloudMail"
        class="drawer-item"
        @click="open(s.cfg.cloudMail.url)"
      >
        主力邮局 · 原版后台 ↗
      </button>
      <button
        v-if="s.cfg.tempMail"
        class="drawer-item"
        @click="open(s.cfg.tempMail.url)"
      >
        临时邮局 · 原版后台 ↗
      </button>
      <p class="muted">
        MuxMail 0.2 · MIT 开源
        <br />
        收件内容不经过第三方中转。
      </p>
    </aside>
  </div>
</template>
