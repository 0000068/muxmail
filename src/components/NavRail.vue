<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref } from "vue";
import {
  copy,
  copyJwt,
  destroy,
  destroyAllTempMailboxes,
  filter,
  makeBox,
  open,
  openCompose,
  openGuide,
  openSettings,
  registerMenuDismisser,
  s,
  starredCount,
  unreadCounts,
} from "../stores/app";
import AppLogo from "./AppLogo.vue";
import Icon from "./Icon.vue";

const props = defineProps<{
  overlay?: boolean;
  inertChrome?: boolean;
}>();

const genRef = ref<HTMLElement>();
const copiedBox = ref("");
const genMenuStyle = ref<Record<string, string>>({});
const ctxBox = ref<{ addr: string; x: number; y: number } | null>(null);
let copyTimer: ReturnType<typeof setTimeout> | undefined;

function shortPrefix(email: string): string {
  const at = email.indexOf("@");
  return at > 0 ? email.slice(0, at) : email;
}

function shortDomain(email: string): string {
  const at = email.indexOf("@");
  return at > 0 ? email.slice(at) : "";
}

async function copyBoxAddr(addr: string) {
  ctxBox.value = null;
  const ok = await copy(addr);
  if (!ok) return;
  copiedBox.value = addr;
  clearTimeout(copyTimer);
  copyTimer = setTimeout(() => {
    copiedBox.value = "";
  }, 1400);
}

function toggleGenMenu() {
  ctxBox.value = null;
  if (s.menu) {
    s.menu = false;
    return;
  }
  const rect = genRef.value?.getBoundingClientRect();
  if (rect) {
    const hasClearAll = (s.cfg.tempMail?.mailboxes.length ?? 0) >= 2;
    const estH = hasClearAll ? 196 : 156;
    const width = Math.max(196, Math.round(rect.width));
    const showUp = window.innerHeight - rect.bottom < estH + 12 && rect.top > estH + 12;
    genMenuStyle.value = showUp
      ? {
          left: `${Math.max(8, rect.left)}px`,
          bottom: `${Math.max(10, window.innerHeight - rect.top + 6)}px`,
          width: `${width}px`,
          transformOrigin: "bottom left",
        }
      : {
          left: `${Math.max(8, rect.left)}px`,
          top: `${Math.max(56, rect.bottom + 6)}px`,
          width: `${width}px`,
          transformOrigin: "top left",
        };
  }
  s.menu = true;
}

function openTempDialog(mode: "create" | "import") {
  s.menu = false;
  s.boxDialog = mode;
}

function openBoxContext(e: MouseEvent, addr: string) {
  s.menu = false;
  const x = Math.min(e.clientX, window.innerWidth - 208);
  const y = Math.min(e.clientY, window.innerHeight - 178);
  ctxBox.value = { addr, x, y };
}

function openBoxMore(e: MouseEvent, addr: string) {
  s.menu = false;
  const rect = (e.currentTarget as HTMLElement).getBoundingClientRect();
  const x = Math.min(rect.right - 180, window.innerWidth - 208);
  const y = Math.min(rect.bottom + 4, window.innerHeight - 178);
  ctxBox.value = { addr, x: Math.max(8, x), y };
}

function onDocDown(e: MouseEvent) {
  const target = e.target as HTMLElement | null;
  if (
    s.menu &&
    target &&
    !genRef.value?.contains(target) &&
    !target.closest(".rail-pop-portal")
  ) {
    s.menu = false;
  }
  if (ctxBox.value && !target?.closest?.(".ctx-menu")) {
    ctxBox.value = null;
  }
}

let stopMenuDismiss: (() => void) | undefined;

onMounted(() => {
  document.addEventListener("mousedown", onDocDown);
  stopMenuDismiss = registerMenuDismisser(() => {
    if (!ctxBox.value) return false;
    ctxBox.value = null;
    return true;
  });
});
onBeforeUnmount(() => {
  stopMenuDismiss?.();
  document.removeEventListener("mousedown", onDocDown);
});
</script>
<template>
  <aside
    class="nav-rail"
    :inert="!s.sidebarOpen"
    :class="{ collapsed: !s.sidebarOpen, 'is-overlay': props.overlay }"
    aria-label="邮局导航"
  >
    <div class="nav-rail-inner">
      <!-- Unified 52px Sidebar Top Header -->
      <header class="rail-topbar" data-tauri-drag-region>
        <div class="rail-brand" data-tauri-drag-region>
          <AppLogo :size="20" />
          <strong>MuxMail</strong>
        </div>
        <div class="rail-topbar-acts" :inert="props.inertChrome">
          <button
            v-if="s.cfg.cloudMail"
            type="button"
            class="mac-tb-btn"
            title="撰写新邮件 (Ctrl+N)"
            aria-label="撰写新邮件"
            @click="openCompose()"
          >
            <Icon name="edit" :size="16" />
          </button>
          <button
            type="button"
            class="mac-tb-btn titlebar-menu"
            :aria-expanded="s.sidebarOpen"
            title="收起导航栏"
            aria-label="收起导航栏"
            @click="s.sidebarOpen = false"
          >
            <Icon name="sidebar" :size="16" />
          </button>
        </div>
      </header>

      <div class="rail-scroll scroll">
        <section class="rail-group">
          <div class="rail-head"><span class="rail-title">个人收藏</span></div>
          <button
            type="button"
            class="rail-item"
            :class="{ active: s.filter === 'all' }"
            @click="filter('all')"
          >
            <Icon name="inbox" :size="15" />
            <span class="rail-label">全部收件箱</span>
            <span v-if="unreadCounts.all > 0" class="rail-count tabular">
              {{ unreadCounts.all > 99 ? "99+" : unreadCounts.all }}
            </span>
          </button>

          <button
            type="button"
            class="rail-item"
            :class="{ active: s.filter === 'starred' }"
            @click="filter('starred')"
          >
            <Icon
              :name="s.filter === 'starred' ? 'star-filled' : 'star'"
              :size="15"
              class="rail-icon-star"
            />
            <span class="rail-label">收藏夹</span>
            <span v-if="starredCount > 0" class="rail-count tabular">
              {{ starredCount > 99 ? "99+" : starredCount }}
            </span>
          </button>

          <button
            v-if="s.cfg.cloudMail"
            type="button"
            class="rail-item"
            :class="{ active: s.filter === 'cloud' && s.kind === 1 }"
            @click="filter('cloud', null, '', 1)"
          >
            <Icon name="send" :size="14" />
            <span class="rail-label">已发送</span>
          </button>
        </section>

        <!-- Cloud Mail Accounts -->
        <section class="rail-group">
          <div class="rail-head">
            <span class="rail-title">{{
              s.cfg.cloudMail?.label || "主力邮局"
            }}</span>
            <button
              v-if="s.cfg.cloudMail"
              type="button"
              class="rail-mini-btn"
              title="在浏览器打开主力邮局原版后台"
              aria-label="打开主力邮局原版后台"
              @click="open(s.cfg.cloudMail.url)"
            >
              <Icon name="external" :size="12" />
            </button>
          </div>

          <template v-if="s.cfg.cloudMail">
            <button
              v-if="s.accounts.length !== 1"
              type="button"
              class="rail-item"
              :class="{
                active:
                  s.filter === 'cloud' && s.kind === 0 && s.account === null,
              }"
              @click="filter('cloud')"
            >
              <Icon name="inbox" :size="15" />
              <span class="rail-label">全部主力</span>
              <span v-if="unreadCounts.cloud > 0" class="rail-count tabular">
                {{ unreadCounts.cloud > 99 ? "99+" : unreadCounts.cloud }}
              </span>
            </button>

            <button
              v-for="a in s.accounts"
              :key="a.accountId"
              type="button"
              class="rail-item rail-account"
              :class="{
                active:
                  s.filter === 'cloud' &&
                  s.kind === 0 &&
                  (s.account === a.accountId ||
                    (s.accounts.length === 1 && s.account === null)),
              }"
              :title="a.email"
              @click="filter('cloud', a.accountId)"
            >
              <Icon name="mail" :size="14" />
              <span class="rail-label rail-addr">
                <b>{{ shortPrefix(a.email) }}</b>
                <small>{{ shortDomain(a.email) }}</small>
              </span>
              <span
                v-if="
                  (s.accounts.length === 1
                    ? unreadCounts.cloud
                    : unreadCounts.byAccount[a.accountId] || 0) > 0
                "
                class="rail-count tabular"
              >
                {{
                  s.accounts.length === 1
                    ? unreadCounts.cloud
                    : unreadCounts.byAccount[a.accountId]
                }}
              </span>
            </button>
          </template>

          <button
            v-else
            type="button"
            class="rail-item rail-add"
            @click="
              s.settingsEditTarget = 'cloud';
              openSettings('connections');
            "
          >
            <Icon name="plus" :size="14" />
            <span class="rail-label">添加主力邮局</span>
          </button>
        </section>

        <!-- Temp Mailboxes -->
        <section class="rail-group rail-temp-group">
          <div class="rail-head">
            <span class="rail-title">{{
              s.cfg.tempMail?.label || "临时邮箱"
            }}</span>
            <div v-if="s.cfg.tempMail" class="row" style="gap: 2px">
              <button
                type="button"
                class="rail-mini-btn"
                title="在浏览器打开临时邮局原版后台"
                aria-label="打开临时邮局原版后台"
                @click="open(s.cfg.tempMail.url)"
              >
                <Icon name="external" :size="12" />
              </button>
            </div>
          </div>

          <template v-if="s.cfg.tempMail">
            <div ref="genRef" class="rail-temp-gen">
              <button
                type="button"
                class="rail-gen-main"
                :class="{ primary: !s.cfg.cloudMail }"
                :disabled="
                  s.busy || s.cfg.tempMail.enableUserCreateEmail === false
                "
                title="一键生成并复制新的临时邮箱"
                @click="makeBox()"
              >
                <Icon
                  :name="s.busy ? 'refresh' : 'bolt'"
                  :size="13"
                  :class="{ spin: s.busy }"
                />
                <span>{{ s.busy ? "生成中…" : "一键生成" }}</span>
              </button>
              <button
                type="button"
                class="rail-gen-caret"
                :class="{ primary: !s.cfg.cloudMail }"
                aria-label="更多临时邮箱创建方式"
                :aria-expanded="s.menu"
                @click="toggleGenMenu"
              >
                <Icon
                  name="chevron-down"
                  :size="12"
                  :style="{
                    transform: s.menu ? 'rotate(180deg)' : undefined,
                    transition: 'transform 0.2s var(--ease-spring)',
                  }"
                />
              </button>
            </div>

            <button
              v-if="s.cfg.tempMail.mailboxes.length > 0"
              type="button"
              class="rail-item"
              :class="{ active: s.filter === 'temp' && !s.address }"
              @click="filter('temp')"
            >
              <Icon name="bolt" :size="14" class="rail-icon-temp" />
              <span class="rail-label">全部临时</span>
              <span v-if="unreadCounts.temp > 0" class="rail-count tabular">
                {{ unreadCounts.temp > 99 ? "99+" : unreadCounts.temp }}
              </span>
            </button>

            <div
              v-for="b in s.cfg.tempMail.mailboxes"
              :key="b.address"
              class="rail-temp-row"
              :class="{
                active: s.filter === 'temp' && s.address === b.address,
                invalid: b.invalid,
              }"
              @contextmenu.prevent="openBoxContext($event, b.address)"
            >
              <button
                type="button"
                class="rail-temp-main"
                :title="b.invalid ? `${b.address}（凭证已失效）` : b.address"
                @click="filter('temp', null, b.address)"
              >
                <Icon name="mail" :size="14" class="rail-icon-temp" />
                <span class="rail-label rail-addr">
                  <b>{{ shortPrefix(b.address) }}</b>
                  <small>{{ shortDomain(b.address) }}</small>
                </span>
                <span
                  v-if="(unreadCounts.byTemp[b.address] || 0) > 0"
                  class="rail-count tabular"
                >
                  {{ unreadCounts.byTemp[b.address] }}
                </span>
              </button>
              <span class="rail-temp-acts">
                <button
                  type="button"
                  class="rail-act-btn"
                  title="复制临时地址"
                  aria-label="复制临时地址"
                  @click.stop="copyBoxAddr(b.address)"
                >
                  <Icon
                    :name="copiedBox === b.address ? 'check' : 'copy'"
                    :size="12"
                  />
                </button>
                <button
                  type="button"
                  class="rail-act-btn"
                  title="更多操作（凭证 / 移除 / 销毁）"
                  aria-label="更多操作"
                  @click.stop="openBoxMore($event, b.address)"
                >
                  <Icon name="more" :size="12" />
                </button>
              </span>
            </div>

            <p v-if="!s.cfg.tempMail.mailboxes.length" class="rail-empty-hint">
              点「一键生成」即刻接码
            </p>
          </template>

          <button
            v-else
            type="button"
            class="rail-item rail-add"
            @click="
              s.settingsEditTarget = 'temp';
              openSettings('connections');
            "
          >
            <Icon name="plus" :size="14" />
            <span class="rail-label">添加临时邮箱</span>
          </button>
        </section>
      </div>

      <footer class="rail-foot">
        <button
          type="button"
          class="rail-foot-btn"
          title="打开设置 (Ctrl+,)"
          @click="openSettings(s.updateInfo?.hasUpdate ? 'about' : undefined)"
        >
          <Icon name="settings" :size="14" />
          <span>设置</span>
          <i v-if="s.updateInfo?.hasUpdate" class="settings-nav-dot" />
        </button>
        <button
          type="button"
          class="rail-foot-icon"
          title="使用与自建指南"
          aria-label="使用与自建指南"
          @click="openGuide('start')"
        >
          <Icon name="book" :size="14" />
        </button>
      </footer>
    </div>

    <!-- Teleported macOS Popover Menu for Temp Generator -->
    <Teleport to="body">
      <Transition name="pop">
        <div
          v-if="s.menu && s.cfg.tempMail"
          class="rail-pop-portal"
          :style="genMenuStyle"
          role="menu"
        >
          <button
            type="button"
            class="pop-menu-item"
            :disabled="!s.cfg.tempMail.enableUserCreateEmail"
            @click="makeBox()"
          >
            <Icon name="bolt" :size="14" />
            <span>普通临时邮箱</span>
          </button>
          <button
            type="button"
            class="pop-menu-item"
            :disabled="
              !s.cfg.tempMail.enableUserCreateEmail ||
              !s.cfg.tempMail.randomSubdomainDomains.length
            "
            @click="makeBox(true)"
          >
            <Icon name="sparkle" :size="14" />
            <span>随机二级子域创建</span>
          </button>
          <button
            type="button"
            class="pop-menu-item"
            :disabled="!s.cfg.tempMail.enableUserCreateEmail"
            @click="openTempDialog('create')"
          >
            <Icon name="plus" :size="14" />
            <span>自定义前缀 / 域名</span>
          </button>
          <button
            type="button"
            class="pop-menu-item"
            @click="openTempDialog('import')"
          >
            <Icon name="import" :size="14" />
            <span>粘贴凭证 (JWT) 导入</span>
          </button>
          <template v-if="s.cfg.tempMail.mailboxes.length >= 2">
            <span class="menu-sep" />
            <button
              type="button"
              class="pop-menu-item danger"
              @click="
                s.menu = false;
                destroyAllTempMailboxes();
              "
            >
              <Icon name="trash" :size="14" />
              <span>
                清空全部临时邮箱 ({{ s.cfg.tempMail.mailboxes.length }})
              </span>
            </button>
          </template>
        </div>
      </Transition>
    </Teleport>

    <!-- Teleported Temp Box Right-Click Menu -->
    <Teleport to="body">
      <Transition name="pop">
        <div
          v-if="ctxBox"
          class="ctx-menu"
          :style="{ left: ctxBox.x + 'px', top: ctxBox.y + 'px' }"
          role="menu"
        >
          <button
            type="button"
            class="pop-menu-item"
            @click="copyBoxAddr(ctxBox.addr)"
          >
            <Icon name="copy" :size="14" />
            <span>复制邮箱地址</span>
          </button>
          <button
            type="button"
            class="pop-menu-item"
            @click="
              copyJwt(ctxBox.addr);
              ctxBox = null;
            "
          >
            <Icon name="key" :size="14" />
            <span>安全复制凭证 (JWT)</span>
          </button>
          <span class="menu-sep" />
          <button
            type="button"
            class="pop-menu-item"
            @click="
              destroy(ctxBox.addr, true);
              ctxBox = null;
            "
          >
            <Icon name="close" :size="14" />
            <span>仅从本机移除</span>
          </button>
          <button
            type="button"
            class="pop-menu-item danger"
            @click="
              destroy(ctxBox.addr, false);
              ctxBox = null;
            "
          >
            <Icon name="trash" :size="14" />
            <span>销毁此临时邮箱</span>
          </button>
        </div>
      </Transition>
    </Teleport>
  </aside>
</template>
