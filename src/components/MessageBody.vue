<script setup lang="ts">
import { computed, onBeforeUnmount, ref, watch } from "vue";
import { mailDocument } from "../safe-mail";
import { open, s } from "../stores/app";
import { safeLink, keyOf } from "../mail-format";
import type { UnifiedMail } from "../types/mail";
import Icon from "./Icon.vue";

const p = defineProps<{
  mail: UnifiedMail;
  forceLight?: boolean;
  embedded?: boolean;
  compact?: boolean;
}>();
const emit = defineEmits<{ shortcut: [event: KeyboardEvent] }>();

const once = ref(false);
const height = ref(72);
const frame = ref<HTMLIFrameElement>();

watch(
  () => [s.cfg.blockRemoteImages, keyOf(p.mail)] as const,
  () => {
    once.value = false;
  },
);

const useDarkSurface = computed(
  () => s.resolvedTheme === "dark" && !p.forceLight,
);

const doc = computed(() =>
  mailDocument(
    p.mail.html,
    (p.mail.source === "cloud" ? s.cfg.cloudMail : s.cfg.tempMail)?.url || "",
    once.value || !s.cfg.blockRemoteImages,
    useDarkSurface.value,
    p.compact,
  ),
);

const useHtml = computed(
  () => Boolean(p.mail.html.trim()) && (doc.value.hasVisibleContent || !p.mail.text.trim()),
);

const parts = computed(() =>
  (p.mail.text || "").split(/(https:\/\/[^\s<>"（）]+)/gi),
);

let observer: ResizeObserver | undefined;
function loaded() {
  observer?.disconnect();
  const d = frame.value?.contentDocument;
  if (!d?.body) return;
  const measure = () => {
    height.value = Math.max(64, Math.ceil(d.body.getBoundingClientRect().height));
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
  <template v-if="useHtml">
    <aside v-if="doc.blocked" class="img-banner">
      <div class="row">
        <Icon name="shield" :size="15" style="color: var(--salt-highlight-text)" />
        <span>已拦截 {{ doc.blocked }} 张外部图片（防追踪保护）</span>
      </div>
      <button
        v-if="!once && s.cfg.blockRemoteImages"
        type="button"
        class="tonal"
        @click="once = true"
      >
        <Icon name="image" :size="13" />
        <span>本次显示 HTTPS 图片</span>
      </button>
    </aside>

    <div
      class="mail-body-wrap"
      :class="{ 'light-paper': !useDarkSurface, embedded: p.embedded }"
    >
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
    </div>
  </template>

  <div v-else :class="p.embedded ? 'plain embedded' : 'salt-card plain'">
    <template v-for="(part, i) in parts" :key="i">
      <a v-if="safeLink(part, true)" href="#" @click.prevent="open(part)">
        {{ part }}
      </a>
      <template v-else>{{ part }}</template>
    </template>
  </div>
</template>
