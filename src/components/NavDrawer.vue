<script setup lang="ts">
import { computed } from "vue";
import {
  APP_VERSION,
  action,
  copy,
  copyJwt,
  destroy,
  filter,
  makeBox,
  open,
  openCompose,
  openGuide,
  prefs,
  s,
} from "../stores/app";
import type { Theme } from "../types/mail";
import AppLogo from "./AppLogo.vue";
import Icon, { type IconName } from "./Icon.vue";

const themes: [Theme, string, IconName][] = [
  ["system", "跟随系统", "monitor"],
  ["light", "浅色", "sun"],
  ["dark", "深色", "moon"],
];

const activeThemeIdx = computed(() =>
  Math.max(
    0,
    themes.findIndex(([m]) => m === s.cfg.theme),
  ),
);

function openSettings() {
  s.drawer = false;
  s.settings = true;
}
</script>
<template>
  <div class="scrim" @click.self="s.drawer = false">
    <aside class="drawer scroll" aria-label="导航抽屉">
      <div class="drawer-head">
        <div class="row" style="gap: 10px">
          <AppLogo :size="30" />
          <div>
            <strong style="font-size: 16px; letter-spacing: -0.02em">MuxMail</strong>
            <small class="muted" style="display: block; margin-top: 1px">
              v{{ APP_VERSION }} · 纯本地开源
            </small>
          </div>
        </div>
        <button
          type="button"
          class="icon-btn"
          aria-label="收起菜单"
          @click="s.drawer = false"
        >
          <Icon name="close" :size="15" />
        </button>
      </div>

      <section class="drawer-section">
        <span class="drawer-section-title">
          {{ s.cfg.cloudMail?.label || "主力邮局" }}
        </span>
        <div class="salt-group">
          <template v-if="s.cfg.cloudMail">
            <button
              type="button"
              class="drawer-list-btn"
              @click="openCompose()"
            >
              <span class="row">
                <Icon name="edit" :size="15" />
                <span>撰写新邮件</span>
              </span>
              <kbd class="kbd-hint">Ctrl N</kbd>
            </button>
            <button
              type="button"
              class="drawer-list-btn"
              :class="{ active: s.filter === 'cloud' && s.account === null }"
              @click="filter('cloud')"
            >
              <span class="row">
                <Icon name="inbox" :size="15" />
                <span>全部主力地址</span>
              </span>
              <Icon
                :name="
                  s.filter === 'cloud' && s.account === null
                    ? 'check'
                    : 'chevron-right'
                "
                :size="14"
              />
            </button>
            <button
              v-for="a in s.accounts"
              :key="a.accountId"
              type="button"
              class="drawer-list-btn"
              :class="{
                active: s.filter === 'cloud' && s.account === a.accountId,
              }"
              @click="filter('cloud', a.accountId)"
            >
              <span class="row">
                <Icon name="mail" :size="14" />
                <span class="truncate mono" style="font-size: 12.5px">
                  {{ a.email }}
                </span>
              </span>
              <Icon
                v-if="s.filter === 'cloud' && s.account === a.accountId"
                name="check"
                :size="14"
              />
            </button>
          </template>
          <button
            v-else
            type="button"
            class="drawer-list-btn"
            @click="openSettings"
          >
            <span class="row">
              <Icon name="plus" :size="15" />
              <span>配置主力邮局</span>
            </span>
            <Icon name="chevron-right" :size="14" />
          </button>
        </div>
      </section>

      <section class="drawer-section">
        <div class="row spread" style="padding: 0 4px">
          <span class="drawer-section-title" style="padding: 0">
            本地临时邮箱（{{ s.cfg.tempMail?.mailboxes.length || 0 }}）
          </span>
          <div v-if="s.cfg.tempMail" class="row" style="gap: 4px">
            <button
              type="button"
              class="ghost"
              style="height: 24px; padding: 0 7px; font-size: 11.5px"
              :disabled="s.busy || !s.cfg.tempMail.enableUserCreateEmail"
              @click="makeBox()"
            >
              <Icon name="plus" :size="12" />
              <span>新建</span>
            </button>
            <button
              type="button"
              class="ghost"
              style="height: 24px; padding: 0 7px; font-size: 11.5px"
              @click="
                s.drawer = false;
                s.boxDialog = 'import';
              "
            >
              <Icon name="import" :size="12" />
              <span>导入</span>
            </button>
          </div>
        </div>

        <div class="salt-group">
          <template v-if="s.cfg.tempMail">
            <div
              v-if="!s.cfg.tempMail.mailboxes.length"
              class="mailbox-item"
            >
              <small class="muted">
                尚未创建临时邮箱，可点左下角「一键临时邮箱」快速生成。
              </small>
            </div>
            <article
              v-for="b in s.cfg.tempMail.mailboxes"
              :key="b.address"
              class="mailbox-item"
            >
              <button
                type="button"
                class="mailbox-addr mono"
                @click="filter('temp', null, b.address)"
              >
                {{ b.address }}
              </button>
              <small v-if="b.invalid" class="error">凭证已失效，可重新导入</small>
              <div class="mailbox-actions">
                <button type="button" @click="copy(b.address)">
                  <Icon name="copy" :size="12" />
                  <span>地址</span>
                </button>
                <button type="button" @click="copyJwt(b.address)">
                  <Icon name="key" :size="12" />
                  <span>凭证</span>
                </button>
                <button
                  type="button"
                  class="danger-btn"
                  style="margin-left: auto"
                  @click="destroy(b.address)"
                >
                  <Icon name="trash" :size="12" />
                  <span>销毁</span>
                </button>
              </div>
            </article>
          </template>
          <button
            v-else
            type="button"
            class="drawer-list-btn"
            @click="openSettings"
          >
            <span class="row">
              <Icon name="plus" :size="15" />
              <span>配置临时邮局</span>
            </span>
            <Icon name="chevron-right" :size="14" />
          </button>
        </div>
      </section>

      <section class="drawer-section">
        <span class="drawer-section-title">外观主题</span>
        <div
          class="segments sliding"
          :style="{ '--seg-count': 3, '--seg-idx': activeThemeIdx }"
        >
          <span class="seg-slider" aria-hidden="true" />
          <button
            v-for="[mode, label, icon] in themes"
            :key="mode"
            type="button"
            class="seg-btn"
            :class="{ active: s.cfg.theme === mode }"
            @click="action(() => prefs({ theme: mode }))"
          >
            <Icon :name="icon" :size="13" />
            <span>{{ label }}</span>
          </button>
        </div>
      </section>

      <section class="drawer-section">
        <span class="drawer-section-title">工具与后台</span>
        <div class="salt-group">
          <button
            type="button"
            class="drawer-list-btn"
            @click="openGuide('start')"
          >
            <span class="row">
              <Icon name="book" :size="15" />
              <span>使用与自建邮局指南</span>
            </span>
            <Icon name="chevron-right" :size="14" />
          </button>
          <button
            type="button"
            class="drawer-list-btn"
            @click="openSettings"
          >
            <span class="row">
              <Icon name="settings" :size="15" />
              <span>应用设置与更新</span>
            </span>
            <Icon name="chevron-right" :size="14" />
          </button>
          <button
            v-if="s.cfg.cloudMail"
            type="button"
            class="drawer-list-btn"
            @click="open(s.cfg.cloudMail.url)"
          >
            <span class="row">
              <Icon name="mail" :size="15" />
              <span>主力邮局 · 原版后台</span>
            </span>
            <Icon name="external" :size="14" />
          </button>
          <button
            v-if="s.cfg.tempMail"
            type="button"
            class="drawer-list-btn"
            @click="open(s.cfg.tempMail.url)"
          >
            <span class="row">
              <Icon name="bolt" :size="15" />
              <span>临时邮局 · 原版后台</span>
            </span>
            <Icon name="external" :size="14" />
          </button>
        </div>
      </section>

      <p class="drawer-foot">
        MIT License · 仅直连用户自建邮局，无第三方中转与遥测。
      </p>
    </aside>
  </div>
</template>
