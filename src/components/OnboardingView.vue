<script setup lang="ts">
import ConnectionCard from "./ConnectionCard.vue";
import { enter, s } from "../stores/app";
</script>
<template>
  <main class="welcome scroll">
    <section>
      <small class="eyebrow">MUXMAIL / 本地工作台</small>
      <h1>把两个邮局，放在一起。</h1>
      <p>连接你自己的一个或两个 HTTPS 邮局，即可在同一处阅读。</p>
      <p class="pill">
        🔒 纯本地存储 · 零遥测 · 绝不上传任何用户数据 · MIT 开源
      </p>
      <div class="cards">
        <ConnectionCard source="cloud" />
        <ConnectionCard source="temp" />
      </div>
      <button
        class="primary enter"
        :disabled="s.cfg.needsOnboarding"
        @click="enter"
      >
        进入 MuxMail →
      </button>
    </section>
  </main>
</template>
