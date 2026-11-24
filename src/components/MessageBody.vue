<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from "vue";
import { mailDocument } from "../safe-mail";
import { open, s } from "../stores/app";
import { safeLink } from "../mail-format";
import type { UnifiedMail } from "../types/mail";
const p = defineProps<{ mail: UnifiedMail }>();
const emit = defineEmits<{ shortcut: [event: KeyboardEvent] }>();
const once = ref(false),
  height = ref(60),
  frame = ref<HTMLIFrameElement>();
watch(
  () => s.cfg.blockRemoteImages,
  () => {
    once.value = false;
  },
);
const doc = computed(() =>
  mailDocument(
    p.mail.html,
    (p.mail.source === "cloud" ? s.cfg.cloudMail : s.cfg.tempMail)?.url || "",
    once.value || !s.cfg.blockRemoteImages,
  ),
);
const parts = computed(() => p.mail.text.split(/(https:\/\/[^\s<>"（）]+)/gi));
let observer: ResizeObserver | undefined;
function loaded() {
  observer?.disconnect();
  const d = frame.value?.contentDocument;
  if (!d?.body) return;
  const measure = () => {
    height.value = Math.ceil(d.body.getBoundingClientRect().height);
  };
  measure();
  observer = new ResizeObserver(measure);
  observer.observe(d.body);
  const intercept = (event: Event) => {
    const node = event.target as HTMLElement | null;
    const a = node?.closest?.("a[href]");
    if (a) {
      event.preventDefault();
      const link = safeLink(a.getAttribute("data-link") || "");
      if (link) void open(link);
    }
  };
  d.addEventListener("click", intercept, true);
  d.addEventListener("auxclick", intercept, true);
  d.addEventListener("keydown", (event) => emit("shortcut", event));
}
onBeforeUnmount(() => observer?.disconnect());
</script>
<template>
  <template v-if="mail.html">
    <aside v-if="doc.blocked" class="banner">
      🛡 已拦截 {{ doc.blocked }} 张外部图片
      <button v-if="!once && s.cfg.blockRemoteImages" @click="once = true">
        本次显示 HTTPS 图片
      </button>
    </aside>
    <iframe
      ref="frame"
      class="paper"
      title="邮件正文"
      sandbox="allow-same-origin"
      referrerpolicy="no-referrer"
      :srcdoc="doc.srcdoc"
      :style="{ height: height + 'px' }"
      @load="loaded"
    />
  </template>
  <div v-else class="plain">
    <template v-for="(part, i) in parts" :key="i">
      <a v-if="safeLink(part, true)" href="#" @click.prevent="open(part)">
        {{ part }}
      </a>
      <template v-else>{{ part }}</template>
    </template>
  </div>
</template>
