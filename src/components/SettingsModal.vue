<script setup lang="ts">
import { api } from "../api/ipc";
import { s, action, ask, prefs, connectionChanged } from "../stores/app";
import ConnectionCard from "./ConnectionCard.vue";
function clear() {
  ask("清空本机所有配置与临时邮箱凭证？请先备份需要保留的凭证。", async () => {
    await api.clear();
    await connectionChanged();
    s.settings = false;
    s.drawer = false;
  });
}
</script>
<template>
  <div class="overlay" @click.self="s.settings = false">
    <section
      class="modal scroll"
      role="dialog"
      aria-modal="true"
      aria-label="设置"
    >
      <header class="row spread">
        <h2>设置</h2>
        <button @click="s.settings = false">关闭</button>
      </header>
      <div class="cards">
        <ConnectionCard source="cloud" edit />
        <ConnectionCard source="temp" edit />
      </div>
      <section class="card">
        <h3>桌面与隐私</h3>
        <label class="check">
          <input
            type="checkbox"
            :checked="s.cfg.closeToTray"
            @change="action(() => prefs({ closeToTray: !s.cfg.closeToTray }))"
          />
          关闭窗口时隐藏到托盘
        </label>
        <label class="check">
          <input
            type="checkbox"
            :checked="s.cfg.blockRemoteImages"
            @change="
              action(() =>
                prefs({ blockRemoteImages: !s.cfg.blockRemoteImages }),
              )
            "
          />
          默认拦截外部追踪图片
        </label>
      </section>
      <section class="card">
        <h3>本地数据与开源透明</h3>
        <p>
          只直连你选择的邮局。配置和凭证存于本机，未加密，请妥善保护系统账户。
        </p>
        <code>{{ s.cfg.configPath || "桌面端显示实际路径" }}</code>
        <p>零遥测 · MIT License · MuxMail Contributors</p>
        <button class="danger" @click="clear">
          清空本机所有配置与临时邮箱凭证
        </button>
      </section>
    </section>
  </div>
</template>
