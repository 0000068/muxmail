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
        <AppLogo :size="58" />
        <h1>欢迎使用 MuxMail</h1>
        <p class="muted">选择要连接的邮局，稍后可在设置中添加其他邮箱。</p>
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

      <div :key="s.onboardingTab" class="mail-enter">
        <ConnectionCard :source="s.onboardingTab" flat />
      </div>

      <footer v-if="!s.cfg.needsOnboarding" class="setup-footer">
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
      <button type="button" class="ghost setup-guide" @click="openGuide('start')">
        <Icon name="book" :size="15" />如何搭建自己的邮局？
      </button>
      <small class="setup-privacy muted">
        <Icon name="lock" :size="12" /> 数据仅存本机 · 直连自建实例 · 零遥测
      </small>
    </section>
  </main>
</template>
