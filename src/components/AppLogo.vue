<script setup lang="ts">
import { useId } from "vue";

withDefaults(defineProps<{ size?: number }>(), { size: 28 });
const uid = useId();
</script>

<template>
  <svg class="app-logo" :width="size" :height="size" viewBox="0 0 64 64" aria-hidden="true">
    <defs>
      <linearGradient :id="uid" x2="0" y2="1">
        <stop stop-color="#53c8ff" />
        <stop offset=".56" stop-color="#1687ff" />
        <stop offset="1" stop-color="#1260df" />
      </linearGradient>
      <linearGradient :id="uid + '-fold'" x2="0" y2="1">
        <stop stop-color="#acd9ff" />
        <stop offset="1" stop-color="#f5fbff" />
      </linearGradient>
    </defs>
    <rect width="64" height="64" rx="15" :fill="`url(#${uid})`" />
    <rect x=".7" y=".7" width="62.6" height="62.6" rx="14.5" fill="none" stroke="white" stroke-opacity=".24" />
    <rect x="10" y="17" width="44" height="32" rx="5" fill="#064fbd" opacity=".3" />
    <rect x="10" y="16" width="44" height="31" rx="5" :fill="`url(#${uid}-fold)`" />
    <path d="M11 45 29 29Q32 26 35 29L53 45Q52 47 49 47H15Q12 47 11 45" fill="white" />
    <path d="M10 20 29 36Q32 38.5 35 36L54 20" fill="#2785ed" />
    <path d="M10.5 19Q12 16 15 16H49Q52 16 53.5 19L34.5 33Q32 35 29.5 33Z" fill="white" />
  </svg>
</template>
