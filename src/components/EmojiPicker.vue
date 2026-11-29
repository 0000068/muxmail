<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from "vue";
import Icon from "./Icon.vue";

const props = withDefaults(
  defineProps<{
    disabled?: boolean;
    placement?: "up" | "down";
  }>(),
  { disabled: false, placement: "up" },
);

const emit = defineEmits<{ select: [emoji: string] }>();

const groups = [
  {
    id: "common",
    label: "常用",
    items: [
      "😊", "😄", "😁", "🙏", "👍", "👌", "🎉", "✅",
      "❤️", "🔥", "💡", "📌", "📎", "📧", "⚡", "✨",
    ],
  },
  {
    id: "faces",
    label: "表情",
    items: [
      "😀", "😉", "😌", "😍", "🤔", "😅", "😂", "🥳",
      "😎", "🤗", "🫡", "🤝", "😮", "😢", "🙇", "🙌",
    ],
  },
  {
    id: "work",
    label: "办公",
    items: [
      "📅", "⏰", "📝", "📊", "📁", "🔗", "🔒", "🔑",
      "🚀", "🎯", "🏆", "💬", "📢", "☕", "🌟", "💯",
    ],
  },
] as const;

const open = ref(false);
const activeGroup = ref(0);
const triggerRef = ref<HTMLButtonElement>();
const popStyle = ref<Record<string, string>>({});

function toggle() {
  if (props.disabled) return;
  if (open.value) {
    open.value = false;
    return;
  }
  const rect = triggerRef.value?.getBoundingClientRect();
  if (rect) {
    const popW = 264;
    const minUpSpace = 148;
    const left = Math.max(10, Math.min(rect.left, window.innerWidth - popW - 10));
    const showUp =
      props.placement === "up"
        ? rect.top > minUpSpace + 12
        : window.innerHeight - rect.bottom < minUpSpace + 12;
    popStyle.value = showUp
      ? {
          left: `${left}px`,
          bottom: `${Math.max(10, window.innerHeight - rect.top + 8)}px`,
          transformOrigin: "bottom left",
        }
      : {
          left: `${left}px`,
          top: `${Math.max(46, rect.bottom + 8)}px`,
          transformOrigin: "top left",
        };
  }
  open.value = true;
}

function pick(emoji: string) {
  emit("select", emoji);
  open.value = false;
}

function onDocDown(e: MouseEvent) {
  if (!open.value) return;
  const target = e.target as HTMLElement | null;
  if (
    target &&
    !triggerRef.value?.contains(target) &&
    !target.closest(".emoji-pop")
  ) {
    open.value = false;
  }
}

function onKey(e: KeyboardEvent) {
  if (e.key === "Escape" && open.value) {
    e.stopPropagation();
    open.value = false;
  }
}

onMounted(() => {
  document.addEventListener("mousedown", onDocDown);
  window.addEventListener("keydown", onKey, true);
});
onBeforeUnmount(() => {
  document.removeEventListener("mousedown", onDocDown);
  window.removeEventListener("keydown", onKey, true);
});
</script>
<template>
  <button
    ref="triggerRef"
    type="button"
    class="icon-btn emoji-trigger"
    :class="{ active: open }"
    :disabled="disabled"
    title="插入表情"
    aria-label="插入表情"
    @click="toggle"
  >
    <Icon name="smile" :size="15" />
  </button>

  <Teleport to="body">
    <Transition name="pop">
      <div
        v-if="open"
        class="emoji-pop"
        :style="popStyle"
        role="dialog"
        aria-label="选择表情"
      >
        <div class="emoji-tabs">
          <button
            v-for="(g, i) in groups"
            :key="g.id"
            type="button"
            class="emoji-tab"
            :class="{ active: activeGroup === i }"
            @click="activeGroup = i"
          >
            {{ g.label }}
          </button>
        </div>
        <div class="emoji-grid">
          <button
            v-for="item in groups[activeGroup].items"
            :key="item"
            type="button"
            class="emoji-cell"
            @click="pick(item)"
          >
            {{ item }}
          </button>
        </div>
      </div>
    </Transition>
  </Teleport>
</template>
