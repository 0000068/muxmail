<script setup lang="ts">
import { computed, ref } from "vue";
import { makeBox, s } from "../stores/app";
const name = ref(""),
  jwt = ref(""),
  domain = ref(
    s.cfg.tempMail?.defaultDomains[0] || s.cfg.tempMail?.domains[0] || "",
  );
const domains = computed(() => [
  ...new Set([
    ...(s.cfg.tempMail?.defaultDomains || []),
    ...(s.cfg.tempMail?.domains || []),
  ]),
]);
function submit() {
  return s.boxDialog === "import"
    ? makeBox(false, undefined, undefined, jwt.value.trim())
    : makeBox(false, name.value, domain.value);
}
</script>
<template>
  <div class="overlay" @click.self="s.boxDialog = ''">
    <form
      class="modal small"
      role="dialog"
      aria-modal="true"
      @submit.prevent="submit"
    >
      <h2>{{ s.boxDialog === "import" ? "导入已有邮箱" : "新建临时邮箱" }}</h2>
      <label v-if="s.boxDialog === 'import'">
        粘贴访问凭证 (JWT)
        <input
          v-model="jwt"
          required
          type="password"
          autocomplete="off"
          autofocus
        />
      </label>
      <template v-else>
        <label>
          邮箱前缀
          <input
            v-model.trim="name"
            :disabled="s.cfg.tempMail?.disableCustomAddressName"
            placeholder="留空由站点随机生成"
          />
        </label>
        <label>
          域名
          <select v-model="domain">
            <option v-for="d in domains" :key="d">{{ d }}</option>
          </select>
        </label>
      </template>
      <p class="muted">凭证仅保存在本机；只向已配置的临时邮局进行校验。</p>
      <div class="row">
        <button type="button" @click="s.boxDialog = ''">取消</button>
        <button class="primary" :disabled="s.busy">
          {{ s.busy ? "处理中…" : "确认" }}
        </button>
      </div>
    </form>
  </div>
</template>
