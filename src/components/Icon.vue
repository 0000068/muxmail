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
  | "envelope-open"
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
  | "filter"
  | "filter-filled"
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
    stroke-width="1.55"
    stroke-linecap="round"
    stroke-linejoin="round"
    aria-hidden="true"
  >
    <template v-if="name === 'menu'">
      <path d="M4.5 7.5h15M4.5 12h15M4.5 16.5h15" />
    </template>
    <!-- SF: magnifyingglass -->
    <template v-else-if="name === 'search'">
      <circle cx="10.75" cy="10.75" r="6.25" />
      <path d="m15.5 15.5 4.25 4.25" />
    </template>
    <!-- SF: xmark -->
    <template v-else-if="name === 'close'">
      <path d="M6.5 6.5 17.5 17.5M17.5 6.5 6.5 17.5" />
    </template>
    <template v-else-if="name === 'minimize'">
      <path d="M5.5 12h13" />
    </template>
    <template v-else-if="name === 'maximize'">
      <rect x="5.5" y="5.5" width="13" height="13" rx="1.75" />
    </template>
    <template v-else-if="name === 'restore'">
      <rect x="5" y="8" width="11" height="11" rx="1.6" />
      <path d="M8.5 8V6.5A1.5 1.5 0 0 1 10 5h7.5A1.5 1.5 0 0 1 19 6.5V14a1.5 1.5 0 0 1-1.5 1.5H16" />
    </template>
    <!-- SF: bolt -->
    <template v-else-if="name === 'bolt'">
      <path d="M13.2 2.5 5.2 13.2h6.3l-.9 8.3 8.2-10.7h-6.3l.7-8.3Z" />
    </template>
    <!-- SF: envelope -->
    <template v-else-if="name === 'mail'">
      <rect x="3" y="5.25" width="18" height="13.5" rx="2.75" />
      <path d="m4.25 6.75 6.65 5.15a1.8 1.8 0 0 0 2.2 0l6.65-5.15" />
    </template>
    <!-- SF: envelope.open -->
    <template v-else-if="name === 'envelope-open'">
      <path d="M3.5 9.6 11 4.4a1.8 1.8 0 0 1 2 0l7.5 5.2v8.15A2.25 2.25 0 0 1 18.25 20H5.75A2.25 2.25 0 0 1 3.5 17.75V9.6Z" />
      <path d="m4 10 6.9 4.5a2 2 0 0 0 2.2 0L20 10" />
    </template>
    <!-- SF: tray (Apple Mail Inbox) -->
    <template v-else-if="name === 'inbox'">
      <path d="M5.75 4.75h12.5a2 2 0 0 1 1.94 1.52l1.25 5.23v5.75A2.5 2.5 0 0 1 18.94 19.75H5.06a2.5 2.5 0 0 1-2.5-2.5V11.5l1.25-5.23a2 2 0 0 1 1.94-1.52Z" />
      <path d="M2.8 12.25h5.25l1.35 2.25a1.4 1.4 0 0 0 1.2.68h2.8a1.4 1.4 0 0 0 1.2-.68l1.35-2.25h5.25" />
    </template>
    <!-- SF: paperplane -->
    <template v-else-if="name === 'send'">
      <path d="M20.6 3.4 3.4 10.6l6.7 2.8 2.8 6.7 7.7-16.7Z" />
      <path d="M10.1 13.4 20.3 3.7" />
    </template>
    <!-- SF: arrow.clockwise -->
    <template v-else-if="name === 'refresh'">
      <path d="M19.5 12a7.5 7.5 0 1 1-2.2-5.3" />
      <path d="M19.5 4.25v4.5h-4.5" />
    </template>
    <!-- SF: chevron.down -->
    <template v-else-if="name === 'chevron-down'">
      <path d="m6.5 9.25 5.5 5.5 5.5-5.5" />
    </template>
    <!-- SF: chevron.right -->
    <template v-else-if="name === 'chevron-right'">
      <path d="m9.25 6.5 5.5 5.5-5.5 5.5" />
    </template>
    <!-- SF: doc.on.doc -->
    <template v-else-if="name === 'copy'">
      <rect x="8.75" y="8.25" width="10.75" height="11.75" rx="2.2" />
      <path d="M15.25 8.25V6.2A2.2 2.2 0 0 0 13.05 4H6.7A2.2 2.2 0 0 0 4.5 6.2v8.85a2.2 2.2 0 0 0 2.2 2.2h2.05" />
    </template>
    <!-- SF: checkmark -->
    <template v-else-if="name === 'check'">
      <path d="m5.25 12.75 4.5 4.5 9-9.5" />
    </template>
    <!-- SF: key -->
    <template v-else-if="name === 'key'">
      <circle cx="8.25" cy="14.25" r="4.25" />
      <path d="m11.35 11.15 7.9-7.9M16.25 6.25l2.5 2.5M18.75 3.75l2 2" />
    </template>
    <!-- SF: trash -->
    <template v-else-if="name === 'trash'">
      <path d="M4.5 6.75h15" />
      <path d="M9.25 6.75V5A1.5 1.5 0 0 1 10.75 3.5h2.5a1.5 1.5 0 0 1 1.5 1.5v1.75" />
      <path d="M6.5 6.75 7.45 18.4A2.2 2.2 0 0 0 9.64 20.5h4.72a2.2 2.2 0 0 0 2.19-2.1L17.5 6.75" />
      <path d="M10.25 10.75v5.75M13.75 10.75v5.75" />
    </template>
    <!-- SF: checkmark.shield -->
    <template v-else-if="name === 'shield'">
      <path d="M12 3.25 5.25 6v5.4c0 4.55 2.9 8.15 6.75 9.35 3.85-1.2 6.75-4.8 6.75-9.35V6L12 3.25Z" />
      <path d="m9.25 12 2 2 3.75-3.85" />
    </template>
    <!-- SF: photo -->
    <template v-else-if="name === 'image'">
      <rect x="3.25" y="5" width="17.5" height="14" rx="2.5" />
      <circle cx="8.75" cy="9.75" r="1.4" />
      <path d="m20.5 16.25-4.25-4.25a1.2 1.2 0 0 0-1.7 0L9.75 16.8l-2-2a1.1 1.1 0 0 0-1.55 0L3.75 17.3" />
    </template>
    <!-- SF: paperclip -->
    <template v-else-if="name === 'paperclip'">
      <path d="m19.8 11.4-8.2 8.2a4.6 4.6 0 0 1-6.5-6.5l8.8-8.8a3.1 3.1 0 0 1 4.4 4.4l-8.8 8.8a1.55 1.55 0 0 1-2.2-2.2l7.8-7.8" />
    </template>
    <!-- SF: arrow.down.to.line -->
    <template v-else-if="name === 'download'">
      <path d="M12 4.25v11.5m0 0-4-4m4 4 4-4M4.75 19.25h14.5" />
    </template>
    <!-- SF: arrow.up.forward.square -->
    <template v-else-if="name === 'external'">
      <path d="M14.25 4.25h5.5v5.5M10.5 13.5l9.25-9.25" />
      <path d="M18 13.75v4a2 2 0 0 1-2 2H6.25a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h4" />
    </template>
    <!-- SF: gearshape -->
    <template v-else-if="name === 'settings'">
      <circle cx="12" cy="12" r="3.1" />
      <path d="M19.1 14.9a1.6 1.6 0 0 0 .32 1.76l.06.06a1.95 1.95 0 1 1-2.76 2.76l-.06-.06a1.6 1.6 0 0 0-1.76-.32 1.6 1.6 0 0 0-.96 1.46v.18a1.95 1.95 0 1 1-3.9 0v-.1a1.6 1.6 0 0 0-1.02-1.46 1.6 1.6 0 0 0-1.76.32l-.06.06a1.95 1.95 0 1 1-2.76-2.76l.06-.06a1.6 1.6 0 0 0 .32-1.76 1.6 1.6 0 0 0-1.46-.96h-.18a1.95 1.95 0 1 1 0-3.9h.1a1.6 1.6 0 0 0 1.46-1.02 1.6 1.6 0 0 0-.32-1.76l-.06-.06a1.95 1.95 0 1 1 2.76-2.76l.06.06a1.6 1.6 0 0 0 1.76.32h.08a1.6 1.6 0 0 0 .96-1.46v-.18a1.95 1.95 0 1 1 3.9 0v.1a1.6 1.6 0 0 0 .96 1.46 1.6 1.6 0 0 0 1.76-.32l.06-.06a1.95 1.95 0 1 1 2.76 2.76l-.06.06a1.6 1.6 0 0 0-.32 1.76v.08a1.6 1.6 0 0 0 1.46.96h.18a1.95 1.95 0 1 1 0 3.9h-.1a1.6 1.6 0 0 0-1.46.96Z" />
    </template>
    <!-- SF: sun.max -->
    <template v-else-if="name === 'sun'">
      <circle cx="12" cy="12" r="3.8" />
      <path d="M12 3.25v1.85M12 18.9v1.85M5.8 5.8l1.3 1.3M16.9 16.9l1.3 1.3M3.25 12H5.1M18.9 12h1.85M5.8 18.2l1.3-1.3M16.9 7.1l1.3-1.3" />
    </template>
    <!-- SF: moon -->
    <template v-else-if="name === 'moon'">
      <path d="M19.5 14.3A7.6 7.6 0 0 1 9.7 4.5a7.8 7.8 0 1 0 9.8 9.8Z" />
    </template>
    <!-- SF: display -->
    <template v-else-if="name === 'monitor'">
      <rect x="3.25" y="4.5" width="17.5" height="11.75" rx="2.2" />
      <path d="M8.75 19.75h6.5M12 16.25v3.5" />
    </template>
    <!-- SF: plus -->
    <template v-else-if="name === 'plus'">
      <path d="M12 5.25v13.5M5.25 12h13.5" />
    </template>
    <!-- SF: square.and.arrow.down -->
    <template v-else-if="name === 'import'">
      <path d="M12 3.75v11m0 0-3.75-3.75M12 14.75l3.75-3.75" />
      <path d="M4.5 14.25v3.5a2.25 2.25 0 0 0 2.25 2.25h10.5a2.25 2.25 0 0 0 2.25-2.25v-3.5" />
    </template>
    <!-- SF: lock -->
    <template v-else-if="name === 'lock'">
      <rect x="5.25" y="10.75" width="13.5" height="9.25" rx="2.25" />
      <path d="M8.25 10.75V7.75a3.75 3.75 0 0 1 7.5 0v3" />
    </template>
    <!-- SF: exclamationmark.circle -->
    <template v-else-if="name === 'alert'">
      <circle cx="12" cy="12" r="8.75" />
      <path d="M12 8.25v4.25" />
      <circle cx="12" cy="15.6" r="0.8" fill="currentColor" stroke="none" />
    </template>
    <!-- SF: eye -->
    <template v-else-if="name === 'eye'">
      <path d="M2.75 12S6.2 6.25 12 6.25 21.25 12 21.25 12 17.8 17.75 12 17.75 2.75 12 2.75 12Z" />
      <circle cx="12" cy="12" r="2.75" />
    </template>
    <!-- SF: eye.slash -->
    <template v-else-if="name === 'eye-off'">
      <path d="M3.5 3.5 20.5 20.5M10.4 10.4a2.6 2.6 0 0 0 3.2 3.2M6.7 7C4.4 8.5 2.75 12 2.75 12s3.45 5.75 9.25 5.75c1.75 0 3.35-.48 4.7-1.28M10 6.45c.65-.13 1.3-.2 2-.2 5.8 0 9.25 5.75 9.25 5.75a15.5 15.5 0 0 1-2.45 3.2" />
    </template>
    <!-- SF: arrow.right -->
    <template v-else-if="name === 'arrow-right'">
      <path d="M5 12h14m0 0-5.25-5.25M19 12l-5.25 5.25" />
    </template>
    <!-- SF: checkmark.circle -->
    <template v-else-if="name === 'check-circle'">
      <circle cx="12" cy="12" r="8.75" />
      <path d="m8.6 12.4 2.2 2.2 4.6-4.8" />
    </template>
    <!-- SF: sparkles -->
    <template v-else-if="name === 'sparkle'">
      <path d="m12 3.5 1.7 5.1 5.1 1.7-5.1 1.7-1.7 5.1-1.7-5.1-5.1-1.7 5.1-1.7L12 3.5Z" />
    </template>
    <!-- SF: square.and.pencil (Apple Mail Compose!) -->
    <template v-else-if="name === 'edit'">
      <path d="M12.25 4.5H6.75A2.5 2.5 0 0 0 4.25 7v10.25a2.5 2.5 0 0 0 2.5 2.5H17a2.5 2.5 0 0 0 2.5-2.5v-5.5" />
      <path d="M18.35 3.85a1.85 1.85 0 0 1 2.6 2.6L12.1 15.3l-3.35.75.75-3.35 8.85-8.85Z" />
    </template>
    <!-- SF: bell -->
    <template v-else-if="name === 'bell'">
      <path d="M6.5 9.5a5.5 5.5 0 1 1 11 0c0 4.6 1.75 6 1.75 6H4.75s1.75-1.4 1.75-6Z" />
      <path d="M10 18.75a2.1 2.1 0 0 0 4 0" />
    </template>
    <!-- SF: bell.slash -->
    <template v-else-if="name === 'bell-off'">
      <path d="M3.5 3.5 20.5 20.5" />
      <path d="M8.8 5.4A5.5 5.5 0 0 1 17.5 9.5c0 2.3.45 3.9.95 4.85" />
      <path d="M6.65 8.65c-.1.28-.15.56-.15.85 0 4.6-1.75 6-1.75 6h10.5" />
      <path d="M10 18.75a2.1 2.1 0 0 0 4 0" />
    </template>
    <!-- SF: arrow.up.left.and.arrow.down.right -->
    <template v-else-if="name === 'expand'">
      <path d="M14.75 4.5h4.75v4.75M19.5 4.5l-6 6M9.25 19.5H4.5v-4.75M4.5 19.5l6-6" />
    </template>
    <!-- SF: book -->
    <template v-else-if="name === 'book'">
      <path d="M4.5 5.75A2.25 2.25 0 0 1 6.75 3.5H19.5v15.5H6.75A2.25 2.25 0 0 0 4.5 21.25V5.75Z" />
      <path d="M4.5 18.25A2.25 2.25 0 0 1 6.75 16H19.5" />
    </template>
    <!-- SF: icloud.slash -->
    <template v-else-if="name === 'cloud-off'">
      <path d="M3.5 3.5 20.5 20.5" />
      <path d="M9.6 6.4A5.25 5.25 0 0 1 18.2 10a3.85 3.85 0 0 1 1.4 7.25" />
      <path d="M7.6 8.6A4.25 4.25 0 0 0 6.75 17.25h9.25" />
    </template>
    <!-- SF: arrow.up.circle -->
    <template v-else-if="name === 'arrow-up-circle'">
      <circle cx="12" cy="12" r="8.75" />
      <path d="M12 15.75v-7.5m0 0-3.25 3.25M12 8.25l3.25 3.25" />
    </template>
    <!-- SF: sidebar.left (authentic macOS sidebar icon with 3 list bars!) -->
    <template v-else-if="name === 'sidebar'">
      <rect x="3" y="4.5" width="18" height="15" rx="2.6" />
      <path d="M9.25 4.75v14.5" />
      <path d="M5.5 8.5h1.5M5.5 11.75h1.5M5.5 15h1.5" />
    </template>
    <!-- SF: line.3.horizontal.decrease.circle (Apple Mail Unread Filter!) -->
    <template v-else-if="name === 'filter'">
      <circle cx="12" cy="12" r="8.75" />
      <path d="M7.75 9.25h8.5M9.5 12.25h5M11 15.25h2" />
    </template>
    <template v-else-if="name === 'filter-filled'">
      <circle cx="12" cy="12" r="9.25" fill="currentColor" stroke="none" />
      <path d="M7.75 9.25h8.5M9.5 12.25h5M11 15.25h2" stroke="#ffffff" stroke-width="1.7" />
    </template>
    <!-- SF: checklist / checkmark.square -->
    <template v-else-if="name === 'check-square'">
      <rect x="4" y="4" width="16" height="16" rx="3.2" />
      <path d="m8.25 12.25 2.6 2.6 5-5.3" />
    </template>
    <!-- Double check mark-all-read -->
    <template v-else-if="name === 'check-double'">
      <path d="m3.25 12.5 3.8 3.8L15.75 7.5" />
      <path d="m11.5 16.25 9.25-9.25" />
    </template>
    <!-- SF: arrowshape.turn.up.left (Apple Mail Reply!) -->
    <template v-else-if="name === 'reply'">
      <path d="M9.5 6.25 3.75 11.25 9.5 16.25v-3.2c4.5 0 7.75 1.15 10.5 4.7-.75-5.35-3.8-8.35-10.5-8.55V6.25Z" />
    </template>
    <!-- SF: arrowshape.turn.up.right (Apple Mail Forward!) -->
    <template v-else-if="name === 'forward'">
      <path d="m14.5 6.25 5.75 5-5.75 5v-3.2c-4.5 0-7.75 1.15-10.5 4.7.75-5.35 3.8-8.35 10.5-8.55V6.25Z" />
    </template>
    <!-- Sort icons -->
    <template v-else-if="name === 'sort-desc'">
      <path d="M4.25 7.5h9.5M4.25 12h6.5M4.25 16.5h3.75" />
      <path d="M17.25 6.25v11.5m0 0-2.75-2.75m2.75 2.75L20 15" />
    </template>
    <template v-else-if="name === 'sort-asc'">
      <path d="M4.25 7.5h9.5M4.25 12h6.5M4.25 16.5h3.75" />
      <path d="M17.25 17.75V6.25m0 0L14.5 9m2.75-2.75L20 9" />
    </template>
    <!-- SF: star / star.fill -->
    <template v-else-if="name === 'star'">
      <path d="m12 3.6 2.5 5.15 5.65.82-4.1 4 .97 5.63L12 16.55 6.98 19.2l.97-5.63-4.1-4 5.65-.82L12 3.6Z" />
    </template>
    <template v-else-if="name === 'star-filled'">
      <path
        fill="currentColor"
        d="m12 3.6 2.5 5.15 5.65.82-4.1 4 .97 5.63L12 16.55 6.98 19.2l.97-5.63-4.1-4 5.65-.82L12 3.6Z"
      />
    </template>
    <!-- SF: face.smiling -->
    <template v-else-if="name === 'smile'">
      <circle cx="12" cy="12" r="8.75" />
      <path d="M8.75 14.35s1.25 1.75 3.25 1.75 3.25-1.75 3.25-1.75" />
      <circle cx="9.25" cy="9.75" r="0.95" fill="currentColor" stroke="none" />
      <circle cx="14.75" cy="9.75" r="0.95" fill="currentColor" stroke="none" />
    </template>
    <!-- SF: ellipsis -->
    <template v-else-if="name === 'more'">
      <circle cx="5.75" cy="12" r="1.35" fill="currentColor" stroke="none" />
      <circle cx="12" cy="12" r="1.35" fill="currentColor" stroke="none" />
      <circle cx="18.25" cy="12" r="1.35" fill="currentColor" stroke="none" />
    </template>
    <!-- SF: arrow.down -->
    <template v-else-if="name === 'arrow-down'">
      <path d="M12 5v14m0 0-5.25-5.25M12 19l5.25-5.25" />
    </template>
  </svg>
</template>
