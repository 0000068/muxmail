<script setup lang="ts">
const props = withDefaults(defineProps<{ size?: number }>(), { size: 28 });
const uid = `ml-${Math.random().toString(36).slice(2, 8)}`;
</script>

<template>
  <svg
    class="app-logo"
    :width="props.size"
    :height="props.size"
    viewBox="0 0 1024 1024"
    aria-hidden="true"
  >
    <defs>
      <linearGradient :id="`${uid}-bg`" x1="0.5" y1="0" x2="0.5" y2="1">
        <stop offset="0%" stop-color="#363638" />
        <stop offset="55%" stop-color="#272729" />
        <stop offset="100%" stop-color="#1B1B1D" />
      </linearGradient>
      <linearGradient :id="`${uid}-rear`" x1="0.15" y1="0" x2="0.85" y2="1">
        <stop offset="0%" stop-color="#E2E4E8" />
        <stop offset="100%" stop-color="#B0B4BC" />
      </linearGradient>
      <linearGradient :id="`${uid}-flap`" x1="0.5" y1="0" x2="0.5" y2="1">
        <stop offset="0%" stop-color="#1494FF" />
        <stop offset="100%" stop-color="#006EE0" />
      </linearGradient>
      <clipPath :id="`${uid}-rc`">
        <rect x="206" y="294" width="494" height="344" rx="34" />
      </clipPath>
      <clipPath :id="`${uid}-fc`">
        <rect x="308" y="388" width="510" height="356" rx="36" />
      </clipPath>
    </defs>

    <rect
      x="28"
      y="28"
      width="968"
      height="968"
      rx="236"
      :fill="`url(#${uid}-bg)`"
    />
    <rect
      x="32"
      y="32"
      width="960"
      height="960"
      rx="232"
      fill="none"
      stroke="rgba(255,255,255,0.14)"
      stroke-width="8"
    />

    <g :clip-path="`url(#${uid}-rc)`">
      <rect x="206" y="294" width="494" height="344" :fill="`url(#${uid}-rear)`" />
      <path d="M 206 294 L 700 294 L 478 486 Q 453 507 428 486 Z" fill="#EAECEF" />
      <path
        d="M 206 300 L 428 488 Q 453 509 478 488 L 700 300"
        fill="none"
        stroke="rgba(110,115,126,0.32)"
        stroke-width="6"
      />
    </g>

    <g :clip-path="`url(#${uid}-fc)`">
      <rect x="308" y="388" width="510" height="356" fill="#FFFFFF" />
      <path
        d="M 308 744 L 516 566 L 610 566 L 818 744 Z"
        fill="rgba(22,30,45,0.05)"
      />
      <path
        d="M 308 388 L 818 388 L 592 586 Q 563 611 534 586 Z"
        :fill="`url(#${uid}-flap)`"
      />
    </g>
  </svg>
</template>
