<script setup lang="ts">
import { computed, ref } from "vue";
import { makeBox, s } from "../stores/app";
import Icon from "./Icon.vue";
import SaltSelect, { type SelectOption } from "./SaltSelect.vue";

const name = ref(""),
  jwt = ref(""),
  domain = ref(
    s.cfg.tempMail?.defaultDomains[0] || s.cfg.tempMail?.domains[0] || "",
  );

const domainOptions = computed<SelectOption[]>(() =>
  [
    ...new Set([
      ...(s.cfg.tempMail?.defaultDomains || []),
      ...(s.cfg.tempMail?.domains || []),
    ]),
  ].map((d) => ({ value: d, label: d })),
);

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
      <header class="modal-head">
        <h2>{{ s.boxDialog === "import" ? "导入已有邮箱" : "新建临时邮箱" }}</h2>
        <button
          type="button"
          class="icon-btn"
          aria-label="关闭弹窗"
          @click="s.boxDialog = ''"
        >
          <Icon name="close" :size="15" />
        </button>
      </header>

      <div class="salt-card">
        <div class="salt-form-group">
          <label v-if="s.boxDialog === 'import'" class="salt-form-row">
            <span class="salt-form-label">访问凭证</span>
            <input
              v-model="jwt"
              class="salt-row-input mono"
              required
              type="password"
              placeholder="粘贴 JWT 凭证"
              autocomplete="off"
              autofocus
            />
          </label>
          <template v-else>
            <label class="salt-form-row">
              <span class="salt-form-label">邮箱前缀</span>
              <input
                v-model.trim="name"
                class="salt-row-input"
                :disabled="s.cfg.tempMail?.disableCustomAddressName"
                placeholder="留空由站点随机生成"
              />
            </label>
            <div class="salt-form-row">
              <span class="salt-form-label">域名</span>
              <SaltSelect
                v-model="domain"
                :options="domainOptions"
                aria-label="域名"
              />
            </div>
          </template>
        </div>
      </div>

      <small class="muted">
        凭证仅保存在本机，只向已配置的临时邮局域名发起校验。
      </small>

      <div class="modal-foot">
        <button type="button" @click="s.boxDialog = ''">取消</button>
        <button class="primary" :disabled="s.busy">
          {{ s.busy ? "处理中…" : "确认" }}
        </button>
      </div>
    </form>
  </div>
</template>
