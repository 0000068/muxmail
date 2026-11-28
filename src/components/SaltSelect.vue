<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from "vue";
import Icon from "./Icon.vue";

export interface SelectOption {
  value: string;
  label: string;
  meta?: string;
}

const props = defineProps<{
  modelValue: string;
  options: SelectOption[];
  ariaLabel?: string;
  placeholder?: string;
}>();
const emit = defineEmits<{ "update:modelValue": [value: string] }>();

const open = ref(false);
const root = ref<HTMLElement>();

const activeLabel = computed(
  () =>
    props.options.find((o) => o.value === props.modelValue)?.label ||
    props.placeholder ||
    "请选择",
);

function pick(value: string) {
  open.value = false;
  if (value !== props.modelValue) emit("update:modelValue", value);
}

function onDocDown(e: MouseEvent) {
  if (open.value && root.value && !root.value.contains(e.target as Node)) {
    open.value = false;
  }
}

function onDocKey(e: KeyboardEvent) {
  if (open.value && e.key === "Escape") {
    e.stopPropagation();
    open.value = false;
  }
}

onMounted(() => {
  document.addEventListener("mousedown", onDocDown);
  document.addEventListener("keydown", onDocKey, true);
});
onBeforeUnmount(() => {
  document.removeEventListener("mousedown", onDocDown);
  document.removeEventListener("keydown", onDocKey, true);
});
</script>
<template>
  <div ref="root" class="salt-select" :class="{ open }">
    <button
      type="button"
      class="salt-select-trigger"
      :aria-label="ariaLabel"
      :aria-expanded="open"
      @click="open = !open"
    >
      <span class="salt-select-text">{{ activeLabel }}</span>
      <Icon name="chevron-down" :size="14" class="salt-select-caret" />
    </button>
    <Transition name="pop">
      <div v-if="open" class="salt-select-menu scroll" role="listbox">
        <button
          v-for="opt in options"
          :key="opt.value"
          type="button"
          role="option"
          class="salt-select-item"
          :class="{ active: opt.value === modelValue }"
          :aria-selected="opt.value === modelValue"
          @click="pick(opt.value)"
        >
          <span class="salt-select-item-label">
            <span class="truncate">{{ opt.label }}</span>
            <small v-if="opt.meta" class="muted">{{ opt.meta }}</small>
          </span>
          <Icon
            v-if="opt.value === modelValue"
            name="check"
            :size="14"
            class="salt-select-check"
          />
        </button>
      </div>
    </Transition>
  </div>
</template>
