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
  openSettings,
  s,
  unreadCounts,
} from "../stores/app";
import Icon from "./Icon.vue";

const tempWrapRef = ref<HTMLElement>();
const copiedBox = ref("");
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
  await copy(addr);
  copiedBox.value = addr;
  clearTimeout(copyTimer);
  copyTimer = setTimeout(() => {
    copiedBox.value = "";
  }, 1400);
}

function openTempDialog(mode: "create" | "import") {
  s.menu = false;
  s.boxDialog = mode;
}

function openBoxContext(e: MouseEvent, addr: string) {
  s.menu = false;
  const x = Math.min(e.clientX, window.innerWidth - 196);
  const y = Math.min(e.clientY, window.innerHeight - 140);
  ctxBox.value = { addr, x, y };
}

function onDocDown(e: MouseEvent) {
  if (
    s.menu &&
    tempWrapRef.value &&
    !tempWrapRef.value.contains(e.target as Node)
  ) {
    s.menu = false;
  }
  if (ctxBox.value && !(e.target as HTMLElement)?.closest?.(".ctx-menu")) {
    ctxBox.value = null;
  }
}

onMounted(() => document.addEventListener("mousedown", onDocDown));
onBeforeUnmount(() => document.removeEventListener("mousedown", onDocDown));
</script>
<template>
  <aside
    class="nav-rail"
    :class="{ collapsed: !s.sidebarOpen }"
    aria-label="邮局导航"
  >
    <div class="nav-rail-inner">
      <div v-if="s.cfg.cloudMail" class="rail-cta">
        <button
          type="button"
          class="primary rail-compose-btn"
          title="撰写新邮件 (Ctrl+N)"
          @click="openCompose()"
        >
          <Icon name="edit" :size="14" />
          <span>写邮件</span>
        </button>
      </div>

      <div class="rail-scroll scroll">
        <!-- Core Views -->
        <section class="rail-group">
          <button
            type="button"
            class="rail-item"
            :class="{ active: s.filter === 'all' }"
            @click="filter('all')"
          >
            <Icon name="inbox" :size="15" />
            <span class="rail-label">全部收件箱</span>
            <span v-if="unreadCounts.all > 0" class="rail-badge">
              {{ unreadCounts.all > 99 ? "99+" : unreadCounts.all }}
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
              <Icon name="mail" :size="14" />
              <span class="rail-label">全部主力</span>
              <span v-if="unreadCounts.cloud > 0" class="rail-badge subtle">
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
              <span class="rail-dot cloud" aria-hidden="true" />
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
                class="rail-badge subtle"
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
        <section ref="tempWrapRef" class="rail-group rail-temp-group">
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
            <div class="rail-temp-gen">
              <button
                type="button"
                class="rail-gen-main"
                :class="s.cfg.cloudMail ? 'tonal' : 'primary'"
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
                :class="s.cfg.cloudMail ? 'tonal' : 'primary'"
                aria-label="更多临时邮箱创建方式"
                :aria-expanded="s.menu"
                @click="s.menu = !s.menu"
              >
                <Icon
                  name="chevron-down"
                  :size="13"
                  :style="{
                    transform: s.menu ? 'rotate(180deg)' : undefined,
                    transition: 'transform 0.24s var(--ease-spring)',
                  }"
                />
              </button>

              <Transition name="pop">
                <div v-if="s.menu" class="pop-menu rail-pop-menu">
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
            </div>

            <button
              v-if="s.cfg.tempMail.mailboxes.length > 0"
              type="button"
              class="rail-item"
              :class="{ active: s.filter === 'temp' && !s.address }"
              @click="filter('temp')"
            >
              <Icon name="bolt" :size="14" />
              <span class="rail-label">全部临时</span>
              <span v-if="unreadCounts.temp > 0" class="rail-badge subtle">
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
                <span class="rail-dot temp" aria-hidden="true" />
                <span class="rail-label rail-addr">
                  <b>{{ shortPrefix(b.address) }}</b>
                  <small>{{ shortDomain(b.address) }}</small>
                </span>
                <span
                  v-if="(unreadCounts.byTemp[b.address] || 0) > 0"
                  class="rail-badge subtle"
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
                  title="复制凭证 (JWT)"
                  aria-label="复制凭证"
                  @click.stop="copyJwt(b.address)"
                >
                  <Icon name="key" :size="12" />
                </button>
                <button
                  type="button"
                  class="rail-act-btn danger"
                  title="销毁此临时邮箱"
                  aria-label="销毁临时邮箱"
                  @click.stop="destroy(b.address)"
                >
                  <Icon name="trash" :size="12" />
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
          @click="openSettings(s.updateInfo?.hasUpdate ? 'about' : undefined)"
        >
          <Icon name="settings" :size="14" />
          <span>设置</span>
          <i v-if="s.updateInfo?.hasUpdate" class="settings-nav-dot" />
        </button>
      </footer>
    </div>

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
            <span>复制凭证 (JWT)</span>
          </button>
          <span class="menu-sep" />
          <button
            type="button"
            class="pop-menu-item danger"
            @click="
              destroy(ctxBox.addr);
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
