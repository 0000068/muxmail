<script setup lang="ts">
import { computed, ref } from "vue";
import { copy, open, openConnectTarget, refresh, s } from "../stores/app";
import type { GuideTab } from "../types/mail";
import AppLogo from "./AppLogo.vue";
import Icon from "./Icon.vue";

const tabs: [GuideTab, string][] = [
  ["start", "快速上手"],
  ["cloud", "主力邮局搭建"],
  ["temp", "临时邮箱搭建"],
];

const activeIdx = computed(() =>
  Math.max(
    0,
    tabs.findIndex(([k]) => k === s.guideTab),
  ),
);

const copiedKey = ref("");
let copyTimer: ReturnType<typeof setTimeout> | undefined;

async function copySnippet(key: string, value: string) {
  const ok = await copy(value);
  if (!ok) return;
  copiedKey.value = key;
  clearTimeout(copyTimer);
  copyTimer = setTimeout(() => {
    copiedKey.value = "";
  }, 1500);
}
function fmtClock(ms: number): string {
  if (!ms) return "尚未拉取";
  const d = new Date(ms);
  return `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}:${String(d.getSeconds()).padStart(2, "0")}`;
}

async function checkFirstMailNow() {
  await refresh();
}
</script>

<template>
  <div class="overlay" @click.self="s.guide = false">
    <section
      class="modal modal-guide"
      role="dialog"
      aria-modal="true"
      aria-label="使用与自建邮局指南"
    >
      <header class="modal-head">
        <div class="row" style="gap: 11px">
          <AppLogo :size="30" />
          <div class="guide-title-copy">
            <h2>使用与自建域名邮箱指南</h2>
            <small class="muted">
              0 元/月自建专属域名邮局 · 纯本地直连 · 零遥测
            </small>
          </div>
        </div>
        <button
          type="button"
          class="icon-btn"
          aria-label="关闭指南"
          @click="s.guide = false"
        >
          <Icon name="close" :size="16" />
        </button>
      </header>

      <div
        class="segments sliding"
        role="tablist"
        aria-label="指南章节"
        :style="{ '--seg-count': tabs.length, '--seg-idx': activeIdx }"
      >
        <span class="seg-slider" aria-hidden="true" />
        <button
          v-for="[key, label] in tabs"
          :key="key"
          type="button"
          role="tab"
          class="seg-btn"
          :class="{ active: s.guideTab === key }"
          :aria-selected="s.guideTab === key"
          @click="s.guideTab = key"
        >
          {{ label }}
        </button>
      </div>

      <div class="guide-body scroll">
          <!-- Tab 1: Quick Start -->
          <div v-if="s.guideTab === 'start'" key="start" class="guide-stack mail-enter">
            <section class="drawer-section">
              <span class="drawer-section-title">3 步开始使用 MuxMail</span>
              <div class="salt-group">
                <div class="guide-step">
                  <span class="step-num tabular">01</span>
                  <div class="guide-step-copy">
                    <strong>准备一个个人域名并托管到 Cloudflare</strong>
                    <small>
                      任意后缀域名均可（支持 Cloudflare 免费套餐，免绑卡），用于开启 Email Routing 收信与免费部署 Workers。
                    </small>
                  </div>
                  <button
                    type="button"
                    class="ghost guide-link-btn"
                    @click="open('https://dash.cloudflare.com')"
                  >
                    <span>Cloudflare</span>
                    <Icon name="external" :size="12" />
                  </button>
                </div>

                <div class="guide-step">
                  <span class="step-num tabular">02</span>
                  <div class="guide-step-copy">
                    <strong>部署 1 或 2 套开源自建邮局后端</strong>
                    <small>
                      MuxMail 是纯本地客户端，不提供托管邮箱账号。你可以按需只搭主力邮局、只搭临时邮箱，或两套同时部署合一使用。
                    </small>
                  </div>
                </div>

                <div class="guide-step">
                  <span class="step-num tabular">03</span>
                  <div class="guide-step-copy">
                    <strong>连接自建实例并验证收到第一封信</strong>
                    <small>
                      在 MuxMail 填入你自己的 HTTPS 实例地址，敏感凭证通过 Windows DPAPI 加密保护在本地。连好后用外部邮箱发一封测试信：主力邮局开启 WSS 时实时到达，临时邮箱按设置的轮询间隔（默认 {{ s.cfg.tempPollSeconds || 30 }} 秒）拉取，也可随时点击下方或顶栏刷新按钮立即检查首信。
                    </small>
                    <div
                      v-if="s.cfg.cloudMail || s.cfg.tempMail"
                      class="guide-kv-list"
                      style="margin-top: 6px"
                    >
                      <span v-if="s.cfg.cloudMail">
                        <b>主力邮局</b>：已鉴权 · 上次取信 {{ fmtClock(s.syncStatus.cloudLastOkMs) }} ·
                        {{ s.syncStatus.cloudMode === "ws" ? "WSS 实时推送" : "20s 增量轮询" }}
                      </span>
                      <span v-if="s.cfg.tempMail">
                        <b>临时邮箱</b>：已鉴权 · 上次取信 {{ fmtClock(s.syncStatus.tempLastOkMs) }} ·
                        {{ s.cfg.tempPollSeconds > 0 ? `每 ${s.cfg.tempPollSeconds}s 轮询` : "仅手动刷新" }}
                      </span>
                    </div>
                  </div>
                  <button
                    v-if="!s.onboarding && (s.cfg.cloudMail || s.cfg.tempMail)"
                    type="button"
                    class="tonal guide-link-btn"
                    :disabled="s.loading"
                    @click="checkFirstMailNow"
                  >
                    <Icon
                      name="refresh"
                      :size="12"
                      :class="{ spin: s.loading }"
                    />
                    <span>{{ s.loading ? "检查中…" : "现在检查首信" }}</span>
                  </button>
                </div>
              </div>
            </section>

            <section class="drawer-section">
              <span class="drawer-section-title">同域名双邮局共存路由示例</span>
              <div class="salt-group">
                <div class="guide-step">
                  <span class="step-num tabular">A</span>
                  <div class="guide-step-copy">
                    <strong>Cloudflare Email Routing 精确规则 → 主力邮局</strong>
                    <small>
                      为常用固定地址（如 <code>me@yourdomain.com</code>、<code>work@yourdomain.com</code>）新建自定义路由规则，动作选「发送到 Worker → cloud-mail」。
                    </small>
                  </div>
                </div>
                <div class="guide-step">
                  <span class="step-num tabular">B</span>
                  <div class="guide-step-copy">
                    <strong>Cloudflare Email Routing Catch-All → 临时邮箱</strong>
                    <small>
                      将 Catch-All 兜底规则指向 <code>cloudflare_temp_email</code> Worker（或给临时邮箱单独使用子域/独立域名）。这样固定地址永不串信，随机前缀全部自动进入临时邮箱接码。
                    </small>
                  </div>
                </div>
              </div>
            </section>

            <section class="drawer-section">
              <span class="drawer-section-title">两套邮局如何分工搭配</span>
              <div class="guide-compare">
                <article class="salt-card guide-role-card">
                  <div class="row spread">
                    <strong>主力邮局</strong>
                    <span class="source-chip">cloud-mail</span>
                  </div>
                  <p class="muted">
                    面向日常通信：多别名统一收信、底部快捷回复、带附件写新信、WSS 实时推送。
                  </p>
                  <button
                    type="button"
                    class="tonal guide-role-btn"
                    @click="s.guideTab = 'cloud'"
                  >
                    <span>查看主力邮局搭建步骤</span>
                    <Icon name="arrow-right" :size="13" />
                  </button>
                </article>

                <article class="salt-card guide-role-card">
                  <div class="row spread">
                    <strong>临时邮箱</strong>
                    <span class="source-chip temp">cloudflare_temp_email</span>
                  </div>
                  <p class="muted">
                    面向注册接码：一键创建随机子域临时邮箱、自动提取验证码、用完即毁不污染主邮箱。
                  </p>
                  <button
                    type="button"
                    class="tonal guide-role-btn"
                    @click="s.guideTab = 'temp'"
                  >
                    <span>查看临时邮箱搭建步骤</span>
                    <Icon name="arrow-right" :size="13" />
                  </button>
                </article>
              </div>
            </section>

            <section class="drawer-section">
              <span class="drawer-section-title">高频桌面快捷键</span>
              <div class="salt-card guide-kbd-grid">
                <div class="guide-kbd-item">
                  <kbd>Ctrl K</kbd>
                  <span>跨邮局搜索邮件、地址与验证码</span>
                </div>
                <div class="guide-kbd-item">
                  <kbd>Ctrl N</kbd>
                  <span>撰写新邮件（支持抄送/密送/附件）</span>
                </div>
                <div class="guide-kbd-item">
                  <kbd>Ctrl 1 / 2 / 3</kbd>
                  <span>快速切换全部 / 主力 / 临时</span>
                </div>
                <div class="guide-kbd-item">
                  <kbd>↑ / ↓ · j / k</kbd>
                  <span>键盘流快速上下切换阅读邮件</span>
                </div>
                <div class="guide-kbd-item">
                  <kbd>Alt M</kbd>
                  <span>任意窗口全局一键唤起或隐藏</span>
                </div>
                <div class="guide-kbd-item">
                  <kbd>Esc</kbd>
                  <span>关闭弹窗，或在主界面一键藏入托盘</span>
                </div>
              </div>
            </section>
          </div>

          <!-- Tab 2: Cloud Mail Setup -->
          <div v-else-if="s.guideTab === 'cloud'" key="cloud" class="guide-stack mail-enter">
            <div class="salt-group">
              <div class="salt-group-item">
                <div class="salt-group-item-copy">
                  <strong>maillab/cloud-mail 开源项目</strong>
                  <small>基于 Cloudflare Workers + D1 + KV + Email Routing 的全功能域名邮局</small>
                </div>
                <div class="row">
                  <button
                    type="button"
                    @click="open('https://github.com/maillab/cloud-mail')"
                  >
                    <span>GitHub 仓库</span>
                    <Icon name="external" :size="13" />
                  </button>
                  <button
                    type="button"
                    class="tonal"
                    @click="open('https://doc.skymail.ink')"
                  >
                    <span>官方文档</span>
                    <Icon name="external" :size="13" />
                  </button>
                </div>
              </div>
            </div>

            <section class="drawer-section">
              <span class="drawer-section-title">搭建与接入步骤</span>
              <div class="salt-group">
                <div class="guide-step">
                  <span class="step-num tabular">01</span>
                  <div class="guide-step-copy">
                    <strong>Fork 仓库并创建 Cloudflare 基础资源</strong>
                    <small>
                      在 Cloudflare 控制台新建 D1 数据库与 KV 命名空间，进入域名的「电子邮件 → Email Routing」：仅装主力邮局可直接开启 Catch-All 指向 Worker；若同域名共存临时邮箱，请改用精确地址规则（如 <code>me@</code>）指向主力 Worker。
                    </small>
                  </div>
                </div>

                <div class="guide-step">
                  <span class="step-num tabular">02</span>
                  <div class="guide-step-copy">
                    <strong>部署 Worker 并绑定自定义 HTTPS 域名</strong>
                    <small>
                      按官方文档配置管理员账号与环境变量后完成部署，给 Worker 绑定一个独立子域（如 <code>https://mail.yourdomain.com</code>），先在浏览器登录确认可正常收信。
                    </small>
                  </div>
                </div>

                <div class="guide-step">
                  <span class="step-num tabular">03</span>
                  <div class="guide-step-copy">
                    <strong>配置发信通道（推荐免费 Resend）</strong>
                    <small>
                      注册 Resend 免费版并完成同一域名的 SPF / DKIM / DMARC 验证，将 API Key 填入 cloud-mail 后台，即可在 MuxMail 内使用底部快捷回复与写信发附件。
                    </small>
                  </div>
                  <button
                    type="button"
                    class="ghost guide-link-btn"
                    @click="open('https://resend.com')"
                  >
                    <span>Resend</span>
                    <Icon name="external" :size="12" />
                  </button>
                </div>

                <div class="guide-step">
                  <span class="step-num tabular">04</span>
                  <div class="guide-step-copy">
                    <strong>在 MuxMail 中填写以下信息完成连接</strong>
                    <div class="guide-kv-list">
                      <span><b>实例地址</b>：<code>https://mail.你的域名</code>（仅含协议与域名，不带后缀路径）</span>
                      <span><b>登录邮箱</b>：你在 cloud-mail 网页端登录的邮箱地址</span>
                      <span><b>登录密码</b>：对应账号的网页端登录密码</span>
                    </div>
                  </div>
                </div>
              </div>
            </section>
          </div>

          <!-- Tab 3: Temp Mail Setup -->
          <div v-else key="temp" class="guide-stack mail-enter">
            <div class="salt-group">
              <div class="salt-group-item">
                <div class="salt-group-item-copy">
                  <strong>dreamhunter2333/cloudflare_temp_email 开源项目</strong>
                  <small>专为接码设计的轻量临时邮局，内置服务端 Rust WASM 邮件解析与随机子域</small>
                </div>
                <div class="row">
                  <button
                    type="button"
                    @click="open('https://github.com/dreamhunter2333/cloudflare_temp_email')"
                  >
                    <span>GitHub 仓库</span>
                    <Icon name="external" :size="13" />
                  </button>
                  <button
                    type="button"
                    class="tonal"
                    @click="open('https://temp-mail-docs.awsl.uk/zh/')"
                  >
                    <span>中文文档</span>
                    <Icon name="external" :size="13" />
                  </button>
                </div>
              </div>
            </div>

            <section class="drawer-section">
              <span class="drawer-section-title">搭建与接入步骤</span>
              <div class="salt-group">
                <div class="guide-step">
                  <span class="step-num tabular">01</span>
                  <div class="guide-step-copy">
                    <strong>部署临时邮局 Worker 与 D1 数据库</strong>
                    <small>
                      按官方中文文档部署后端 Worker（支持 GitHub Actions 自动部署），开启域名 Email Routing Catch-All 转发给 Worker，绑定自定义域名（如 <code>https://temp.yourdomain.com</code>）。
                    </small>
                  </div>
                </div>

                <div class="guide-step">
                  <span class="step-num tabular">02</span>
                  <div class="guide-step-copy">
                    <strong>建议设置站点访问密码（防止他人滥用）</strong>
                    <small>
                      在后端环境变量中配置 <code>PASSWORDS</code>，开启后仅凭密码才可创建和读取临时邮箱；建议保持临时邮局「仅收不发」，保护主域名发信信誉。
                    </small>
                  </div>
                  <button
                    type="button"
                    class="ghost guide-copy-btn"
                    @click="copySnippet('pw', 'PASSWORDS')"
                  >
                    <Icon
                      :name="copiedKey === 'pw' ? 'check' : 'copy'"
                      :size="12"
                    />
                    <span>{{ copiedKey === "pw" ? "已复制" : "复制键名" }}</span>
                  </button>
                </div>

                <div class="guide-step">
                  <span class="step-num tabular">03</span>
                  <div class="guide-step-copy">
                    <strong>可选：开启随机二级子域防风控</strong>
                    <small>
                      在域名 DNS 增加通配 <code>*</code> MX 记录并配置 <code>RANDOM_SUBDOMAIN_DOMAINS</code>，即可在 MuxMail 左下角小箭头一键生成随机子域临时邮箱。
                    </small>
                  </div>
                  <button
                    type="button"
                    class="ghost guide-copy-btn"
                    @click="copySnippet('sub', 'RANDOM_SUBDOMAIN_DOMAINS')"
                  >
                    <Icon
                      :name="copiedKey === 'sub' ? 'check' : 'copy'"
                      :size="12"
                    />
                    <span>{{ copiedKey === "sub" ? "已复制" : "复制键名" }}</span>
                  </button>
                </div>

                <div class="guide-step">
                  <span class="step-num tabular">04</span>
                  <div class="guide-step-copy">
                    <strong>在 MuxMail 中填写信息并一键建号</strong>
                    <div class="guide-kv-list">
                      <span><b>实例地址</b>：<code>https://temp.你的域名</code></span>
                      <span><b>访问密码</b>：若设置了 <code>PASSWORDS</code> 填其中之一，未设置可留空</span>
                      <span><b>开启了 Turnstile 人机验证？</b>：桌面端无法直接过网页人机验证，请先在自建网页端创建邮箱并复制 JWT，再通过「粘贴凭证 (JWT) 导入」无缝同步收码</span>
                    </div>
                  </div>
                </div>
              </div>
            </section>
          </div>
      </div>

      <footer class="guide-foot">
        <button
          type="button"
          class="ghost"
          @click="open('https://github.com/0000068/muxmail')"
        >
          <span>MuxMail 开源主页</span>
          <Icon name="external" :size="13" />
        </button>
        <div class="row">
          <button type="button" @click="s.guide = false">关闭</button>
          <button
            v-if="s.guideTab === 'temp'"
            type="button"
            class="primary"
            @click="openConnectTarget('temp')"
          >
            <span>去配置临时邮箱</span>
            <Icon name="arrow-right" :size="14" />
          </button>
          <button
            v-else
            type="button"
            class="primary"
            @click="openConnectTarget('cloud')"
          >
            <span>去配置主力邮局</span>
            <Icon name="arrow-right" :size="14" />
          </button>
        </div>
      </footer>
    </section>
  </div>
</template>
