<script setup lang="ts">
// Authentic Moriafly/SaltUI Switcher (Switcher.kt):
// 46x26 pill track where an unchecked hollow ring morphs into a vertical bar when checked.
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
