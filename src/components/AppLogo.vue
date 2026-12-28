<script setup lang="ts">
import { useId } from "vue";

withDefaults(defineProps<{ size?: number }>(), { size: 28 });
const uid = useId();
</script>

<template>
  <svg class="app-logo" :width="size" :height="size" viewBox="0 0 64 64" aria-hidden="true">
    <defs>
      <linearGradient :id="uid" x1="0" y1="0" x2="0" y2="1">
        <stop offset="0%" stop-color="#3bc0ff" />
        <stop offset="52%" stop-color="#1182ff" />
        <stop offset="100%" stop-color="#0b5ce0" />
      </linearGradient>
      <linearGradient :id="uid + '-body'" x1="0" y1="0" x2="0" y2="1">
        <stop offset="0%" stop-color="#ffffff" />
        <stop offset="100%" stop-color="#e8f3ff" />
      </linearGradient>
      <linearGradient :id="uid + '-flap'" x1="0" y1="0" x2="0" y2="1">
        <stop offset="0%" stop-color="#ffffff" />
        <stop offset="100%" stop-color="#f2f8ff" />
      </linearGradient>
    </defs>
    <rect width="64" height="64" rx="14.5" :fill="`url(#${uid})`" />
    <rect
      x="0.75"
      y="0.75"
      width="62.5"
      height="62.5"
      rx="13.75"
      fill="none"
      stroke="white"
      stroke-opacity="0.24"
      stroke-width="1.2"
    />
    <!-- Subtle cast shadow beneath envelope -->
    <rect x="11" y="18.5" width="42" height="30" rx="5" fill="#053ea6" opacity="0.28" />
    <!-- Envelope body -->
    <rect x="11" y="17" width="42" height="30" rx="4.8" :fill="`url(#${uid}-body)`" />
    <!-- Bottom fold seam -->
    <path
      d="M12.2 45.6 29.5 30.8a3.8 3.8 0 0 1 5 0l17.3 14.8"
      fill="none"
      stroke="#b7d8fb"
      stroke-width="1.4"
      stroke-linecap="round"
    />
    <!-- Top flap shadow -->
    <path
      d="M11.6 19.6 29.7 34.4a3.6 3.6 0 0 0 4.6 0l18.1-14.8"
      fill="none"
      stroke="#1e7eed"
      stroke-opacity="0.34"
      stroke-width="2.4"
    />
    <!-- Top flap -->
    <path
      d="M11.5 19.8A4.2 4.2 0 0 1 15.6 17h32.8a4.2 4.2 0 0 1 4.1 2.8L34.3 33.4a3.6 3.6 0 0 1-4.6 0L11.5 19.8Z"
      :fill="`url(#${uid}-flap)`"
    />
  </svg>
</template>
