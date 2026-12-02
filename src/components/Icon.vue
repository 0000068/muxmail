<script setup lang="ts">
export type IconName =
  | "menu"
  | "search"
  | "close"
  | "minimize"
  | "maximize"
  | "restore"
  | "bolt"
  | "mail"
  | "inbox"
  | "send"
  | "refresh"
  | "chevron-down"
  | "chevron-right"
  | "copy"
  | "check"
  | "key"
  | "trash"
  | "shield"
  | "image"
  | "paperclip"
  | "download"
  | "external"
  | "settings"
  | "sun"
  | "moon"
  | "monitor"
  | "plus"
  | "import"
  | "lock"
  | "alert"
  | "eye"
  | "eye-off"
  | "arrow-right"
  | "check-circle"
  | "sparkle"
  | "edit"
  | "bell"
  | "bell-off"
  | "expand"
  | "book"
  | "cloud-off"
  | "arrow-up-circle"
  | "sidebar"
  | "check-square"
  | "check-double"
  | "reply"
  | "forward"
  | "sort-desc"
  | "sort-asc"
  | "star"
  | "star-filled"
  | "smile"
  | "more"
  | "arrow-down";

withDefaults(defineProps<{ name: IconName; size?: number }>(), { size: 16 });
</script>
<template>
  <svg
    class="icon"
    :width="size"
    :height="size"
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.8"
    stroke-linecap="round"
    stroke-linejoin="round"
    aria-hidden="true"
  >
    <template v-if="name === 'menu'">
      <path d="M4 7h16M4 12h16M4 17h16" />
    </template>
    <template v-else-if="name === 'search'">
      <circle cx="11" cy="11" r="7" />
      <path d="m20 20-3.5-3.5" />
    </template>
    <template v-else-if="name === 'close'">
      <path d="M18 6 6 18M6 6l12 12" />
    </template>
    <template v-else-if="name === 'minimize'">
      <path d="M5 12h14" />
    </template>
    <template v-else-if="name === 'maximize'">
      <rect x="5" y="5" width="14" height="14" rx="1.5" />
    </template>
    <template v-else-if="name === 'restore'">
      <rect x="4.5" y="8" width="11.5" height="11.5" rx="1.5" />
      <path d="M8 8V6a1.5 1.5 0 0 1 1.5-1.5H18A1.5 1.5 0 0 1 19.5 6v8.5A1.5 1.5 0 0 1 18 16h-2" />
    </template>
    <template v-else-if="name === 'bolt'">
      <path d="M13 2 4.5 13.5H12L11 22l8.5-11.5H12L13 2Z" />
    </template>
    <template v-else-if="name === 'mail'">
      <rect x="3" y="5" width="18" height="14" rx="2.5" />
      <path d="m4.5 7 7.5 5.5L19.5 7" />
    </template>
    <template v-else-if="name === 'inbox'">
      <path d="M4 13V6.5A2.5 2.5 0 0 1 6.5 4h11A2.5 2.5 0 0 1 20 6.5V13" />
      <path d="M3 13h5.5l1.5 2.5h4L15.5 13H21v4.5a2.5 2.5 0 0 1-2.5 2.5h-13A2.5 2.5 0 0 1 3 17.5V13Z" />
    </template>
    <template v-else-if="name === 'send'">
      <path d="m21 3-9.5 9.5" />
      <path d="m21 3-6.5 18-3.5-8-8-3.5L21 3Z" />
    </template>
    <template v-else-if="name === 'refresh'">
      <path d="M20 12a8 8 0 1 1-2.35-5.65" />
      <path d="M20 4v5h-5" />
    </template>
    <template v-else-if="name === 'chevron-down'">
      <path d="m6 9 6 6 6-6" />
    </template>
    <template v-else-if="name === 'chevron-right'">
      <path d="m9 6 6 6-6 6" />
    </template>
    <template v-else-if="name === 'copy'">
      <rect x="9" y="9" width="11" height="11" rx="2" />
      <path d="M5 15H4.5A1.5 1.5 0 0 1 3 13.5v-9A1.5 1.5 0 0 1 4.5 3h9A1.5 1.5 0 0 1 15 4.5V5" />
    </template>
    <template v-else-if="name === 'check'">
      <path d="m5 12.5 4.5 4.5L19 7.5" />
    </template>
    <template v-else-if="name === 'key'">
      <circle cx="8" cy="14" r="4.5" />
      <path d="m11.5 11 7.5-7.5M16 6.5l2.5 2.5M19 3.5l2 2" />
    </template>
    <template v-else-if="name === 'trash'">
      <path d="M4 7h16M10 11v6M14 11v6M6 7l1 12.5A2 2 0 0 0 9 21h6a2 2 0 0 0 2-1.5L18 7M9 7V4.5A1.5 1.5 0 0 1 10.5 3h3A1.5 1.5 0 0 1 15 4.5V7" />
    </template>
    <template v-else-if="name === 'shield'">
      <path d="M12 3 5 6v5.5c0 4.6 3 8.2 7 9.5 4-1.3 7-4.9 7-9.5V6l-7-3Z" />
      <path d="m9.5 12 1.8 1.8 3.7-3.8" />
    </template>
    <template v-else-if="name === 'image'">
      <rect x="3" y="5" width="18" height="14" rx="2.5" />
      <circle cx="8.5" cy="10" r="1.5" />
      <path d="m21 16-4.5-4.5-5.5 5.5-2.5-2.5L4 19" />
    </template>
    <template v-else-if="name === 'paperclip'">
      <path d="m20.5 11.5-8.6 8.6a5 5 0 0 1-7.1-7.1l9.2-9.2a3.3 3.3 0 0 1 4.7 4.7l-9.2 9.2a1.6 1.6 0 1 1-2.3-2.3l8.1-8.1" />
    </template>
    <template v-else-if="name === 'download'">
      <path d="M12 4v11m0 0-4-4m4 4 4-4M4 19h16" />
    </template>
    <template v-else-if="name === 'external'">
      <path d="M14 4h6v6M10 14 20 4M18 14v4.5a1.5 1.5 0 0 1-1.5 1.5h-11A1.5 1.5 0 0 1 4 18.5v-11A1.5 1.5 0 0 1 5.5 6H10" />
    </template>
    <template v-else-if="name === 'settings'">
      <circle cx="12" cy="12" r="3" />
      <path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09a1.65 1.65 0 0 0-1-1.51 1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09a1.65 1.65 0 0 0 1.51-1 1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33h.01a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82v.01a1.65 1.65 0 0 0 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1Z" />
    </template>
    <template v-else-if="name === 'sun'">
      <circle cx="12" cy="12" r="4" />
      <path d="M12 2.5v2M12 19.5v2M4.93 4.93l1.41 1.41M17.66 17.66l1.41 1.41M2.5 12h2M19.5 12h2M4.93 19.07l1.41-1.41M17.66 6.34l1.41-1.41" />
    </template>
    <template v-else-if="name === 'moon'">
      <path d="M20 14.5A8 8 0 0 1 9.5 4a8.2 8.2 0 1 0 10.5 10.5Z" />
    </template>
    <template v-else-if="name === 'monitor'">
      <rect x="3" y="4" width="18" height="12" rx="2" />
      <path d="M8.5 20h7M12 16v4" />
    </template>
    <template v-else-if="name === 'plus'">
      <path d="M12 5v14M5 12h14" />
    </template>
    <template v-else-if="name === 'import'">
      <path d="M12 3v12m0 0-4-4m4 4 4-4" />
      <path d="M4 14.5V18a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-3.5" />
    </template>
    <template v-else-if="name === 'lock'">
      <rect x="5" y="11" width="14" height="9" rx="2" />
      <path d="M8 11V7.5a4 4 0 0 1 8 0V11" />
    </template>
    <template v-else-if="name === 'alert'">
      <circle cx="12" cy="12" r="9" />
      <path d="M12 8v4.5M12 16h.01" />
    </template>
    <template v-else-if="name === 'eye'">
      <path d="M2.5 12S6 6 12 6s9.5 6 9.5 6-3.5 6-9.5 6-9.5-6-9.5-6Z" />
      <circle cx="12" cy="12" r="2.75" />
    </template>
    <template v-else-if="name === 'eye-off'">
      <path d="M3 3l18 18M10.6 10.6a2.5 2.5 0 0 0 3.4 3.4M6.5 6.8C4.2 8.4 2.5 12 2.5 12s3.5 6 9.5 6c1.8 0 3.4-.5 4.8-1.3M10 6.2A9.8 9.8 0 0 1 12 6c6 0 9.5 6 9.5 6a16 16 0 0 1-2.5 3.3" />
    </template>
    <template v-else-if="name === 'arrow-right'">
      <path d="M5 12h14m0 0-5.5-5.5M19 12l-5.5 5.5" />
    </template>
    <template v-else-if="name === 'check-circle'">
      <circle cx="12" cy="12" r="9" />
      <path d="m8.5 12.5 2.3 2.3 4.7-5" />
    </template>
    <template v-else-if="name === 'sparkle'">
      <path d="m12 3 1.8 5.2L19 10l-5.2 1.8L12 17l-1.8-5.2L5 10l5.2-1.8L12 3Z" />
    </template>
    <template v-else-if="name === 'edit'">
      <path d="M12 4H6a2 2 0 0 0-2 2v12a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-6" />
      <path d="M18.5 3.5a2.12 2.12 0 0 1 3 3L12 16l-4 1 1-4 9.5-9.5Z" />
    </template>
    <template v-else-if="name === 'bell'">
      <path d="M6 9a6 6 0 1 1 12 0c0 5 2 6.5 2 6.5H4s2-1.5 2-6.5Z" />
      <path d="M10 19a2 2 0 0 0 4 0" />
    </template>
    <template v-else-if="name === 'bell-off'">
      <path d="M3 3l18 18" />
      <path d="M8.6 5.2A6 6 0 0 1 18 9c0 2.5.5 4.2 1 5.2" />
      <path d="M6.2 8.2C6 8.5 6 8.7 6 9c0 5-2 6.5-2 6.5h11.5" />
      <path d="M10 19a2 2 0 0 0 4 0" />
    </template>
    <template v-else-if="name === 'expand'">
      <path d="M15 4h5v5M20 4l-6.5 6.5M9 20H4v-5M4 20l6.5-6.5" />
    </template>
    <template v-else-if="name === 'book'">
      <path d="M4 5.5A2.5 2.5 0 0 1 6.5 3H20v16H6.5A2.5 2.5 0 0 0 4 21.5V5.5Z" />
      <path d="M4 18.5A2.5 2.5 0 0 1 6.5 16H20" />
    </template>
    <template v-else-if="name === 'cloud-off'">
      <path d="M3 3l18 18" />
      <path d="M9.6 6.2A5.5 5.5 0 0 1 18.5 10a4 4 0 0 1 1.4 7.4" />
      <path d="M7.5 8.5A4.5 4.5 0 0 0 6.5 17.5h9.5" />
    </template>
    <template v-else-if="name === 'arrow-up-circle'">
      <circle cx="12" cy="12" r="9" />
      <path d="M12 16V8m0 0-3.5 3.5M12 8l3.5 3.5" />
    </template>
    <template v-else-if="name === 'sidebar'">
      <rect x="3" y="4" width="18" height="16" rx="2.5" />
      <path d="M9 4v16" />
    </template>
    <template v-else-if="name === 'check-square'">
      <rect x="3.5" y="3.5" width="17" height="17" rx="3.5" />
      <path d="m8 12.2 2.8 2.8 5.2-5.5" />
    </template>
    <template v-else-if="name === 'check-double'">
      <path d="m2.5 12.5 4 4L16 7" />
      <path d="m11.5 16.5 9.5-9.5" />
    </template>
    <template v-else-if="name === 'reply'">
      <path d="m9 6-6 5.5L9 17" />
      <path d="M3 11.5h11a6 6 0 0 1 6 6V19" />
    </template>
    <template v-else-if="name === 'forward'">
      <path d="m15 6 6 5.5-6 5.5" />
      <path d="M21 11.5H10a6 6 0 0 0-6 6V19" />
    </template>
    <template v-else-if="name === 'sort-desc'">
      <path d="M4 7h10M4 12h7M4 17h4" />
      <path d="M17 6v12m0 0-3-3m3 3 3-3" />
    </template>
    <template v-else-if="name === 'sort-asc'">
      <path d="M4 7h10M4 12h7M4 17h4" />
      <path d="M17 18V6m0 0-3 3m3-3 3 3" />
    </template>
    <template v-else-if="name === 'star'">
      <path d="m12 3.2 2.65 5.38 5.94.86-4.3 4.19 1.02 5.91L12 16.75l-5.31 2.79 1.02-5.91-4.3-4.19 5.94-.86L12 3.2Z" />
    </template>
    <template v-else-if="name === 'star-filled'">
      <path
        fill="currentColor"
        d="m12 3.2 2.65 5.38 5.94.86-4.3 4.19 1.02 5.91L12 16.75l-5.31 2.79 1.02-5.91-4.3-4.19 5.94-.86L12 3.2Z"
      />
    </template>
    <template v-else-if="name === 'smile'">
      <circle cx="12" cy="12" r="9" />
      <path d="M8.5 14.5s1.3 1.8 3.5 1.8 3.5-1.8 3.5-1.8" />
      <circle cx="9" cy="9.5" r="0.9" fill="currentColor" stroke="none" />
      <circle cx="15" cy="9.5" r="0.9" fill="currentColor" stroke="none" />
    </template>
    <template v-else-if="name === 'more'">
      <circle cx="5.5" cy="12" r="1.4" fill="currentColor" stroke="none" />
      <circle cx="12" cy="12" r="1.4" fill="currentColor" stroke="none" />
      <circle cx="18.5" cy="12" r="1.4" fill="currentColor" stroke="none" />
    </template>
    <template v-else-if="name === 'arrow-down'">
      <path d="M12 5v14m0 0-5.5-5.5M12 19l5.5-5.5" />
    </template>
  </svg>
</template>
