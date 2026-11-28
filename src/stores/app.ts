import { computed, reactive, watch } from "vue";
import { isTauri } from "@tauri-apps/api/core";
import { api } from "../api/ipc";
import { codeOf, keyOf, preview, sender } from "../mail-format";
import type {
  Account,
  Filter,
  Preferences,
  PublicConfig,
  ServiceError,
  UnifiedMail,
} from "../types/mail";

const defaults: PublicConfig = {
  theme: "system",
  closeToTray: true,
  blockRemoteImages: true,
  listPaneWidth: 320,
  configPath: "",
  needsOnboarding: true,
  cloudMail: null,
  tempMail: null,
};
export const s = reactive({
  cfg: structuredClone(defaults),
  resolvedTheme: "light" as "light" | "dark",
  ready: false,
  onboarding: true,
  onboardingRevision: 0,
  startupError: "",
  mails: [] as UnifiedMail[],
  accounts: [] as Account[],
  errors: [] as ServiceError[],
  filter: "all" as Filter,
  account: null as number | null,
  address: "",
  kind: 0,
  search: "",
  serverSearch: "",
  selected: "",
  cursor: 0,
  more: false,
  total: 0,
  loading: false,
  drawer: false,
  settings: false,
  menu: false,
  boxDialog: "" as "" | "create" | "import",
  busy: false,
  notice: "",
  noticeKind: "info" as "info" | "error",
  confirm: null as null | { title: string; action: () => Promise<void> },
});
const localRead = new Set<string>();
let searchSeed: UnifiedMail[] = [];
let generation = 0,
  timer: ReturnType<typeof setTimeout>;
export function notify(message: string, kind: "info" | "error" = "info") {
  s.notice = message;
  s.noticeKind = kind;
  clearTimeout(timer);
  timer = setTimeout(() => {
    s.notice = "";
  }, 4200);
}
export async function action(fn: () => Promise<unknown>, success?: string) {
  try {
    await fn();
    if (success) notify(success, "info");
  } catch (e) {
    notify(String(e), "error");
  }
}
export const copy = (text: string) =>
  action(() => api.copy(text), "已复制到剪贴板");
export const open = (url: string) => action(() => api.open(url));
export const copyJwt = (address: string) =>
  action(() => api.copyJwt(address), "访问凭证已复制");
export async function loadConfig() {
  s.cfg = await api.config();
}
export async function init() {
  if (isTauri()) {
    try {
      await loadConfig();
    } catch (e) {
      s.startupError = String(e);
    }
  }
  s.onboarding = s.cfg.needsOnboarding;
  s.ready = true;
  if (!s.onboarding) await refresh();
}
export function resetList() {
  ++generation;
  s.loading = false;
  s.mails = [];
  s.selected = "";
  s.errors = [];
  s.accounts = [];
  s.cursor = 0;
  s.more = false;
  s.total = 0;
  s.account = null;
  s.address = "";
  s.kind = 0;
  s.search = "";
  s.serverSearch = "";
  localRead.clear();
  searchSeed = [];
}
export async function connectionChanged() {
  resetList();
  await loadConfig();
  if (s.cfg.needsOnboarding) {
    s.onboardingRevision++;
    s.filter = "all";
    s.onboarding = true;
    s.settings = false;
    s.drawer = false;
  } else if (!s.onboarding) await refresh();
}
export async function enter() {
  s.onboarding = false;
  await refresh();
}
export async function refresh(append = false) {
  const ticket = ++generation;
  s.loading = true;
  try {
    const res = await api.inbox({
      cloudAccountId: s.filter === "cloud" ? s.account : null,
      cloudType: s.filter === "cloud" ? s.kind : 0,
      cloudCursorId: append ? s.cursor : 0,
      searchText: s.serverSearch,
    });
    if (ticket !== generation) return;
    s.errors = res.errors;
    const rows = new Map<string, UnifiedMail>();
    if (s.serverSearch) for (const m of searchSeed) rows.set(keyOf(m), m);
    if (append) {
      const tempFailed = res.errors.some((e) => e.source === "temp");
      for (const m of s.mails) {
        if (m.source === "cloud" || tempFailed) rows.set(keyOf(m), m);
      }
    }
    for (const m of res.mails) {
      if (localRead.has(keyOf(m))) m.unread = false;
      rows.set(keyOf(m), m);
    }
    s.mails = [...rows.values()].sort(
      (a, b) => b.timestampMs - a.timestampMs || b.id - a.id,
    );
    if (!append || !res.errors.some((e) => e.source === "cloud")) {
      s.accounts = res.cloudAccounts;
      s.cursor = res.cloudCursorId;
      s.more = res.cloudHasMore;
      s.total = res.cloudTotal;
    }
    if (s.cfg.tempMail) s.cfg.tempMail.mailboxes = res.tempMailboxes;
  } catch (e) {
    if (ticket === generation) notify(String(e), "error");
  } finally {
    if (ticket === generation) s.loading = false;
  }
}
export const visible = computed(() =>
  s.mails.filter((m) => {
    if (s.filter !== "all" && s.filter !== m.source) return false;
    if (s.filter === "temp" && s.address && s.address !== m.tempAddress)
      return false;
    const q = s.search.trim().toLocaleLowerCase();
    return (
      !q ||
      [
        sender(m),
        m.senderAddress,
        m.recipient,
        m.subject,
        preview(m),
        codeOf(m),
      ].some((x) => x.toLocaleLowerCase().includes(q))
    );
  }),
);
export const selected = computed(() =>
  visible.value.find((m) => keyOf(m) === s.selected),
);
export const unreadCounts = computed(() => {
  let cloud = 0,
    temp = 0;
  for (const m of s.mails) {
    if (!m.unread) continue;
    if (m.source === "cloud") cloud++;
    else temp++;
  }
  return { all: cloud + temp, cloud, temp };
});
export function filter(f: Filter, account: number | null = null, address = "") {
  s.drawer = false;
  s.menu = false;
  if (
    (f === "cloud" && !s.cfg.cloudMail) ||
    (f === "temp" && !s.cfg.tempMail)
  ) {
    s.settings = true;
    return;
  }
  s.filter = f;
  s.account = account;
  s.address = address;
  s.selected = "";
  s.kind = 0;
  if (!s.onboarding) changeListScope();
}
export function changeListScope() {
  searchSeed = [];
  s.selected = "";
  s.mails = [];
  s.more = false;
  void refresh();
}
watch(
  () => s.search,
  (q) => {
    if (!q && s.serverSearch) {
      s.serverSearch = "";
      searchSeed = [];
      void refresh();
    }
  },
);
export function searchHistory() {
  // Server-side subject hits supplement existing local sender/address/code hits.
  searchSeed = s.search.trim()
    ? visible.value.filter((m) => m.source === "cloud")
    : [];
  s.serverSearch = s.search.trim();
  void refresh();
}
export async function prefs(change: Partial<Preferences>) {
  const { theme, closeToTray, blockRemoteImages, listPaneWidth } = s.cfg;
  const next: Preferences = {
    theme,
    closeToTray,
    blockRemoteImages,
    listPaneWidth,
    ...change,
  };
  // HiDPI pointer drag can yield fractional pixels; Rust expects u32.
  next.listPaneWidth = Math.round(Math.max(260, Math.min(460, next.listPaneWidth)));
  await api.preferences(next);
  Object.assign(s.cfg, next);
}
export function ask(title: string, fn: () => Promise<void>) {
  s.menu = false;
  s.confirm = { title, action: fn };
}
export async function confirmAction() {
  const confirm = s.confirm;
  s.confirm = null;
  if (confirm) await action(confirm.action);
}
export function destroy(address: string) {
  ask(`销毁 ${address}？服务器上的邮箱和本地凭证将被移除。`, async () => {
    await api.destroy(address);
    if (s.address === address) s.address = "";
    await loadConfig();
    await refresh();
    notify("临时邮箱已移除");
  });
}
export async function makeBox(
  random = false,
  name?: string,
  domain?: string,
  jwt?: string,
) {
  if (s.busy) return;
  if (!s.cfg.tempMail) {
    s.settings = true;
    return;
  }
  s.busy = true;
  s.menu = false;
  try {
    const box =
      jwt === undefined
        ? await api.create(random, name, domain)
        : await api.importBox(jwt);
    s.boxDialog = "";
    s.drawer = false;
    await loadConfig();
    s.filter = "temp";
    s.address = box.address;
    s.selected = "";
    notify(
      jwt === undefined
        ? `已创建并复制 ${box.address}`
        : `已导入 ${box.address}`,
    );
    await refresh();
  } catch (e) {
    notify(String(e), "error");
    await action(loadConfig);
  } finally {
    s.busy = false;
  }
}
export function selectRelative(delta: 1 | -1) {
  const list = visible.value;
  if (!list.length) return;
  const idx = list.findIndex((m) => keyOf(m) === s.selected);
  const nextIdx =
    idx === -1
      ? delta > 0
        ? 0
        : list.length - 1
      : Math.max(0, Math.min(list.length - 1, idx + delta));
  s.selected = keyOf(list[nextIdx]);
}
export function toggleQuickTheme() {
  const next = s.resolvedTheme === "dark" ? "light" : "dark";
  return action(() => prefs({ theme: next }));
}
export function mark(m: UnifiedMail) {
  return action(async () => {
    await api.read(m.source, m.id, m.tempAddress);
    m.unread = false;
    if (m.source === "temp") localRead.add(keyOf(m));
  });
}
export function remove(m: UnifiedMail) {
  ask(`删除「${m.subject || "无主题"}」？此操作不可撤销。`, async () => {
    await api.delete(m.source, m.id, m.tempAddress);
    searchSeed = searchSeed.filter((row) => keyOf(row) !== keyOf(m));
    s.selected = "";
    await refresh();
    notify("邮件已删除");
  });
}
