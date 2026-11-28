<script setup lang="ts">
import { computed } from "vue";
import AppLogo from "./AppLogo.vue";
import ConnectionCard from "./ConnectionCard.vue";
import Icon from "./Icon.vue";
import { enter, openGuide, s } from "../stores/app";

const tabIdx = computed(() => (s.onboardingTab === "cloud" ? 0 : 1));
const connectedCount = computed(
  () => (s.cfg.cloudMail ? 1 : 0) + (s.cfg.tempMail ? 1 : 0),
);
</script>
<template>
  <main class="welcome scroll">
    <section class="setup-sheet">
      <header class="setup-header">
        <div class="row" style="gap: 12px">
          <AppLogo :size="38" />
          <div class="setup-header-copy">
            <h1>连接到你的邮局</h1>
            <p class="muted">
              配置主力邮局或临时邮箱（可只连其一，随时在设置中增改）
            </p>
          </div>
        </div>
      </header>

      <div
        class="segments sliding"
        role="tablist"
        aria-label="选择要配置的邮局类型"
        :style="{ '--seg-count': 2, '--seg-idx': tabIdx }"
      >
        <span class="seg-slider" aria-hidden="true" />
        <button
          type="button"
          role="tab"
          class="seg-btn"
          :class="{ active: s.onboardingTab === 'cloud' }"
          :aria-selected="s.onboardingTab === 'cloud'"
          @click="s.onboardingTab = 'cloud'"
        >
          <span>主力邮局</span>
          <i v-if="s.cfg.cloudMail" class="tab-ok-dot" aria-label="已连接" />
        </button>
        <button
          type="button"
          role="tab"
          class="seg-btn"
          :class="{ active: s.onboardingTab === 'temp' }"
          :aria-selected="s.onboardingTab === 'temp'"
          @click="s.onboardingTab = 'temp'"
        >
          <span>临时邮箱</span>
          <i v-if="s.cfg.tempMail" class="tab-ok-dot" aria-label="已连接" />
        </button>
      </div>

      <Transition name="mail-swap" mode="out-in">
        <ConnectionCard :key="s.onboardingTab" :source="s.onboardingTab" flat />
      </Transition>

      <button
        type="button"
        class="salt-card guide-entry-row"
        @click="openGuide('start')"
      >
        <span class="row" style="gap: 10px">
          <Icon name="book" :size="16" class="guide-entry-icon" />
          <span class="guide-entry-copy">
            <strong>还没有自建域名邮局？</strong>
            <small class="muted">
              查看 3 分钟免费部署与上手指南（Cloudflare 零月费）
            </small>
          </span>
        </span>
        <Icon name="chevron-right" :size="15" class="muted" />
      </button>

      <footer class="setup-footer">
        <small class="muted">
          纯本地存储 · 零遥测 · 直连自建实例 · MIT 开源
        </small>
        <div class="row">
          <button
            v-if="
              connectedCount === 1 &&
              s.onboardingTab === 'cloud' &&
              !s.cfg.tempMail
            "
            type="button"
            class="ghost"
            @click="s.onboardingTab = 'temp'"
          >
            继续配置临时邮箱
          </button>
          <button
            v-else-if="
              connectedCount === 1 &&
              s.onboardingTab === 'temp' &&
              !s.cfg.cloudMail
            "
            type="button"
            class="ghost"
            @click="s.onboardingTab = 'cloud'"
          >
            继续配置主力邮局
          </button>
          <button
            type="button"
            class="primary setup-enter"
            :disabled="s.cfg.needsOnboarding"
            @click="enter"
          >
            <span>进入收件箱</span>
            <Icon name="arrow-right" :size="15" />
          </button>
        </div>
      </footer>
    </section>
  </main>
</template>
