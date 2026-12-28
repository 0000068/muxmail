<script setup lang="ts">
// Native macOS Sequoia toggle switch (38x22 capsule with circular white knob)
defineProps<{
  modelValue: boolean;
  label?: string;
  disabled?: boolean;
}>();
const emit = defineEmits<{ "update:modelValue": [value: boolean] }>();
</script>
<template>
  <button
    type="button"
    role="switch"
    class="salt-switch"
    :class="{ on: modelValue }"
    :aria-checked="modelValue"
    :aria-label="label"
    :disabled="disabled"
    @click="emit('update:modelValue', !modelValue)"
  >
    <span class="salt-switch-track" aria-hidden="true">
      <span class="salt-switch-glyph" />
    </span>
  </button>
</template>
