<script setup lang="ts">
import { computed, ref } from "vue";
import ConnectionCard from "./ConnectionCard.vue";
import Icon from "./Icon.vue";
import { enter, s } from "../stores/app";
import type { Source } from "../types/mail";

const tab = ref<Source>("cloud");
const tabIdx = computed(() => (tab.value === "cloud" ? 0 : 1));
const connectedCount = computed(
  () => (s.cfg.cloudMail ? 1 : 0) + (s.cfg.tempMail ? 1 : 0),
);
</script>
<template>
  <main class="welcome scroll">
    <section class="setup-sheet">
      <header class="setup-header">
        <h1>连接到你的邮局</h1>
        <p class="muted">
          配置主力邮局或临时邮箱（可只连其一，随时在设置中增改）
        </p>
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
          :class="{ active: tab === 'cloud' }"
          :aria-selected="tab === 'cloud'"
          @click="tab = 'cloud'"
        >
          <span>主力邮局</span>
          <i v-if="s.cfg.cloudMail" class="tab-ok-dot" aria-label="已连接" />
        </button>
        <button
          type="button"
          role="tab"
          class="seg-btn"
          :class="{ active: tab === 'temp' }"
          :aria-selected="tab === 'temp'"
          @click="tab = 'temp'"
        >
          <span>临时邮箱</span>
          <i v-if="s.cfg.tempMail" class="tab-ok-dot" aria-label="已连接" />
        </button>
      </div>

      <Transition name="mail-swap" mode="out-in">
        <ConnectionCard :key="tab" :source="tab" flat />
      </Transition>

      <footer class="setup-footer">
        <small class="muted">
          纯本地存储 · 零遥测 · 直连自建实例 · MIT 开源
        </small>
        <div class="row">
          <button
            v-if="connectedCount === 1 && tab === 'cloud' && !s.cfg.tempMail"
            type="button"
            class="ghost"
            @click="tab = 'temp'"
          >
            继续配置临时邮箱
          </button>
          <button
            v-else-if="
              connectedCount === 1 && tab === 'temp' && !s.cfg.cloudMail
            "
            type="button"
            class="ghost"
            @click="tab = 'cloud'"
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
