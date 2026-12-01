import { computed, reactive, watch } from "vue";
import { isTauri } from "@tauri-apps/api/core";
import { api } from "../api/ipc";
import { codeOf, keyOf, preview, sender } from "../mail-format";
import type {
  Account,
  ComposeDraft,
  FetchScope,
  Filter,
  GuideTab,
  Preferences,
  PublicConfig,
  SendEmailArgs,
  ServiceError,
  Source,
  SyncStatus,
  UnifiedMail,
  UpdateInfo,
  UpdateProgress,
} from "../types/mail";

export const APP_VERSION = "1.7.1";

const STARRED_STORAGE_KEY = "muxmail:starred:v2";
const LEGACY_STARRED_KEY = "muxmail:starred:v1";
const READER_MODE_STORAGE_KEY = "muxmail:reader-mode:v1";

function loadReaderMode(): "chat" | "single" {
  try {
    return localStorage.getItem(READER_MODE_STORAGE_KEY) === "single"
      ? "single"
      : "chat";
  } catch {
    return "chat";
  }
}

export function setReaderMode(mode: "chat" | "single") {
  s.readerMode = mode;
  try {
    localStorage.setItem(READER_MODE_STORAGE_KEY, mode);
  } catch {
    // Ignore storage quota issues.
  }
}

function loadStarredStore(): Record<string, string[]> {
  try {
    const raw = localStorage.getItem(STARRED_STORAGE_KEY);
    if (raw) {
      const parsed = JSON.parse(raw);
      if (parsed && typeof parsed === "object" && !Array.isArray(parsed)) {
        return parsed as Record<string, string[]>;
      }
    }
    const legacy = localStorage.getItem(LEGACY_STARRED_KEY);
    if (legacy) {
      const arr = JSON.parse(legacy);
      if (Array.isArray(arr)) {
        return { _legacy: arr.filter((x): x is string => typeof x === "string") };
      }
    }
  } catch {
    // Ignore corrupt localStorage entries.
  }
  return {};
}

function saveStarredStore(map: Record<string, string[]>) {
  try {
    localStorage.setItem(STARRED_STORAGE_KEY, JSON.stringify(map));
    localStorage.removeItem(LEGACY_STARRED_KEY);
  } catch {
    // Ignore storage quota issues.
  }
}

export type SettingsTab = "connections" | "sync" | "appearance" | "about";

const defaults: PublicConfig = {
  theme: "system",
  closeToTray: true,
  blockRemoteImages: true,
  listPaneWidth: 320,
  dnd: false,
  globalShortcutEnabled: true,
  autostart: false,
  tempPollSeconds: 30,
  showNotificationDetails: false,
  tempSessionOnlyCache: true,
  configPath: "",
  needsOnboarding: true,
  secretsProtected: false,
  cloudMail: null,
  tempMail: null,
};

const defaultSyncStatus: SyncStatus = {
  cloudMode: "idle",
  cloudDetail: "",
  cloudLastOkMs: 0,
  cloudLastError: "",
  tempMode: "idle",
  tempLastOkMs: 0,
  tempLastError: "",
  shortcutRegistered: true,
  dnd: false,
};

export interface ConfirmDialog {
  title: string;
  confirmLabel?: string;
  secondaryLabel?: string;
  secondaryAction?: () => Promise<void>;
  action: () => Promise<void>;
}

export const s = reactive({
  cfg: structuredClone(defaults),
  syncStatus: structuredClone(defaultSyncStatus),
  resolvedTheme: "light" as "light" | "dark",
  ready: false,
  onboarding: true,
  onboardingTab: "cloud" as Source,
  onboardingRevision: 0,
  startupError: "",
  mails: [] as UnifiedMail[],
  inboxPool: [] as UnifiedMail[],
  sentPool: [] as UnifiedMail[],
  readerMode: loadReaderMode(),
  accounts: [] as Account[],
  errors: [] as ServiceError[],
  filter: "all" as Filter,
  account: null as number | null,
  address: "",
  kind: 0,
  search: "",
  serverSearch: "",
  unreadOnly: false,
  sortAsc: false,
  lastSyncedAt: 0,
  initialSyncDone: false,
  batchMode: false,
  checkedKeys: [] as string[],
  starredKeys: [] as string[],
  quickDrafts: {} as Record<string, string>,
  uncertainSend: "" as string,
  batchBusy: false,
  selected: "",
  activeMail: null as UnifiedMail | null,
  cursor: 0,
  more: false,
  total: 0,
  loading: false,
  usingCache: false,
  cacheBytes: 0,
  cacheCount: 0,
  cacheUpdatedAt: 0,
  sending: false,
  sidebarOpen: true,
  settings: false,
  settingsTab: "connections" as SettingsTab,
  settingsEditTarget: "" as Source | "",
  guide: false,
  guideTab: "start" as GuideTab,
  menu: false,
  boxDialog: "" as "" | "create" | "import",
  compose: null as ComposeDraft | null,
  checkingUpdate: false,
  installingUpdate: false,
  updateInfo: null as UpdateInfo | null,
  updateError: "",
  updateProgress: null as UpdateProgress | null,
  busy: false,
  notice: "",
  noticeKind: "info" as "info" | "error",
  confirm: null as null | ConfirmDialog,
});

const localRead = new Set<string>();
const lastSelectedByScope: Record<string, string> = {};
let starredStore = loadStarredStore();
let searchSeed: UnifiedMail[] = [];
let generation = 0,
  lastSentFetchAt = 0,
  timer: ReturnType<typeof setTimeout>;

export function ownerScopeKey(): string {
  const c = s.cfg.cloudMail
    ? `${s.cfg.cloudMail.url.toLowerCase()}|${s.cfg.cloudMail.email.toLowerCase()}`
    : "";
  const t = s.cfg.tempMail ? s.cfg.tempMail.url.toLowerCase() : "";
  return `${c}::${t}` || "_none";
}

function listScopeKey(): string {
  return `${ownerScopeKey()}|${s.filter}|${s.kind}|${s.account ?? ""}|${s.address}`;
}

function syncStarredForOwner() {
  const owner = ownerScopeKey();
  if (starredStore[owner]) {
    s.starredKeys = [...starredStore[owner]];
    return;
  }
  if (starredStore._legacy && owner !== "_none") {
    starredStore[owner] = [...starredStore._legacy];
    delete starredStore._legacy;
    saveStarredStore(starredStore);
    s.starredKeys = [...starredStore[owner]];
    return;
  }
  s.starredKeys = [];
}

export function selectMail(mail: UnifiedMail | null) {
  if (!mail) {
    s.selected = "";
    s.activeMail = null;
    return;
  }
  const k = keyOf(mail);
  s.selected = k;
  s.activeMail = mail;
  lastSelectedByScope[listScopeKey()] = k;
  s.uncertainSend = "";
}

export function openSettings(tab?: SettingsTab) {
  if (tab) s.settingsTab = tab;
  s.menu = false;
  s.settings = true;
}

export function notify(message: string, kind: "info" | "error" = "info") {
  s.notice = message;
  s.noticeKind = kind;
  clearTimeout(timer);
  timer = setTimeout(() => {
    s.notice = "";
  }, 4500);
}

export async function action(
  fn: () => Promise<unknown>,
  success?: string,
): Promise<boolean> {
  try {
    await fn();
    if (success) notify(success, "info");
    return true;
  } catch (e) {
    notify(String(e), "error");
    return false;
  }
}

export const copy = (text: string, secret = false) =>
  action(
    () => api.copy(text, secret),
    secret ? "已安全复制（不写入剪贴板历史）" : "已复制到剪贴板",
  );
export const open = (url: string) => action(() => api.open(url));
export const copyJwt = (address: string) =>
  action(
    () => api.copyJwt(address),
    "访问凭证已安全复制（不写入剪贴板历史）",
  );

export function openGuide(tab: GuideTab = "start") {
  s.menu = false;
  s.guideTab = tab;
  s.guide = true;
}

export function openConnectTarget(src: Source) {
  s.guide = false;
  s.menu = false;
  if (s.onboarding) {
    s.onboardingTab = src;
  } else {
    s.settingsEditTarget = src;
    s.settingsTab = "connections";
    s.settings = true;
  }
}

export async function loadConfig() {
  s.cfg = await api.config();
  syncStarredForOwner();
}

export async function loadSyncStatus() {
  if (!isTauri()) return;
  try {
    s.syncStatus = await api.syncStatus();
  } catch {
    // Non-fatal on startup before sync loop emits its first snapshot.
  }
}

export async function refreshCacheStats() {
  if (!isTauri()) return;
  try {
    const cached = await api.cachedInbox();
    s.cacheBytes = cached.cacheBytes;
    s.cacheCount = cached.mails.length;
    s.cacheUpdatedAt = cached.updatedAtMs;
  } catch {
    // Ignore transient read issues.
  }
}

async function hydrateFromCache() {
  if (!isTauri()) return;
  try {
    const cached = await api.cachedInbox();
    s.cacheBytes = cached.cacheBytes;
    s.cacheCount = cached.mails.length;
    s.cacheUpdatedAt = cached.updatedAtMs;
    if (cached.mails.length && !s.mails.length) {
      s.mails = cached.mails;
      s.inboxPool = cached.mails;
      s.accounts = cached.cloudAccounts;
      s.usingCache = true;
    }
  } catch {
    // Non-fatal: live fetch will still run immediately.
  }
}

export async function clearMailCache() {
  await api.clearCache();
  s.cacheBytes = 0;
  s.cacheCount = 0;
  s.cacheUpdatedAt = 0;
  s.usingCache = false;
  notify("本地离线邮件缓存已清空");
}

export async function checkUpdate(silentError = false) {
  if (s.checkingUpdate || s.installingUpdate) return;
  if (!isTauri()) {
    s.updateInfo = {
      currentVersion: APP_VERSION,
      latestVersion: APP_VERSION,
      hasUpdate: false,
      releaseName: `MuxMail v${APP_VERSION}`,
      notes: "",
      publishedAt: "",
      releaseUrl: "https://github.com/0000068/muxmail/releases",
      installerName: null,
      installerSize: 0,
      verifiedDownloadReady: false,
      publisherKeyEmbedded: false,
      signatureVerified: false,
    };
    return;
  }
  s.checkingUpdate = true;
  s.updateError = "";
  try {
    const info = await api.checkUpdate();
    s.updateInfo = info;
    if (!info.hasUpdate && !silentError) {
      notify(`当前 v${info.currentVersion} 已是最新版本`);
    }
  } catch (e) {
    s.updateError = String(e);
    if (!silentError) notify(String(e), "error");
  } finally {
    s.checkingUpdate = false;
  }
}

export async function installUpdate() {
  if (s.installingUpdate) return;
  s.installingUpdate = true;
  s.updateError = "";
  s.updateProgress = {
    stage: "downloading",
    downloaded: 0,
    total: s.updateInfo?.installerSize ?? 0,
    message: "准备下载更新…",
  };
  try {
    await api.installUpdate();
  } catch (e) {
    s.updateError = String(e);
    notify(String(e), "error");
  } finally {
    s.installingUpdate = false;
  }
}

export async function init() {
  if (isTauri()) {
    try {
      await loadConfig();
      await loadSyncStatus();
    } catch (e) {
      s.startupError = String(e);
    }
  }
  s.onboarding = s.cfg.needsOnboarding;
  if (!s.onboarding) {
    await hydrateFromCache();
  }
  s.ready = true;
  if (!s.onboarding) await refresh();
}

export function resetList() {
  ++generation;
  s.loading = false;
  s.usingCache = false;
  s.initialSyncDone = false;
  s.mails = [];
  s.inboxPool = [];
  s.sentPool = [];
  lastSentFetchAt = 0;
  s.selected = "";
  s.activeMail = null;
  s.quickDrafts = {};
  s.uncertainSend = "";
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
  s.batchMode = false;
  s.checkedKeys = [];
  localRead.clear();
  for (const k of Object.keys(lastSelectedByScope)) delete lastSelectedByScope[k];
  searchSeed = [];
}

export async function connectionChanged() {
  resetList();
  await loadConfig();
  await loadSyncStatus();
  await refreshCacheStats();
  if (s.cfg.needsOnboarding) {
    s.onboardingRevision++;
    s.filter = "all";
    s.onboarding = true;
    s.settings = false;
    s.menu = false;
    s.compose = null;
    starredStore = {};
    saveStarredStore({});
    s.starredKeys = [];
  } else if (!s.onboarding) await refresh();
}

export async function enter() {
  s.onboarding = false;
  await refresh();
}

function currentFetchScope(append: boolean): FetchScope {
  if (append) return "cloud";
  if (s.filter === "cloud" || s.kind === 1) return "cloud";
  if (s.filter === "temp") return "temp";
  return "all";
}

export async function refresh(append = false, forcedScope?: FetchScope) {
  const ticket = ++generation;
  const scope = forcedScope ?? currentFetchScope(append);
  const tempAddr =
    scope === "temp" && s.address ? s.address : null;
  s.loading = true;
  try {
    const res = await api.inbox({
      cloudAccountId: s.filter === "cloud" ? s.account : null,
      cloudType: s.filter === "cloud" ? s.kind : 0,
      cloudCursorId: append ? s.cursor : 0,
      searchText: s.serverSearch,
      scope,
      tempAddress: tempAddr,
    });
    if (ticket !== generation) return;
    s.initialSyncDone = true;

    // Merge errors per fetched scope so retrying one source doesn't hide the other's real error.
    if (scope === "all") {
      s.errors = res.errors;
    } else {
      s.errors = [
        ...s.errors.filter((e) => e.source !== scope),
        ...res.errors,
      ];
    }

    const cloudFailed = res.errors.some((e) => e.source === "cloud");
    const tempFailed = res.errors.some((e) => e.source === "temp");
    const allConnectedFailed =
      scope === "all" &&
      (!s.cfg.cloudMail || cloudFailed) &&
      (!s.cfg.tempMail || tempFailed);

    const rows = new Map<string, UnifiedMail>();
    if (s.serverSearch) for (const m of searchSeed) rows.set(keyOf(m), m);
    for (const m of s.mails) {
      const keep =
        (append && m.source === "cloud") ||
        (scope === "cloud" && m.source === "temp") ||
        (scope === "temp" && m.source === "cloud") ||
        (scope === "temp" && tempAddr && m.source === "temp" && m.tempAddress !== tempAddr) ||
        (m.source === "cloud" && cloudFailed) ||
        (m.source === "temp" && tempFailed);
      if (keep) rows.set(keyOf(m), m);
    }
    for (const m of res.mails) {
      if (localRead.has(keyOf(m))) m.unread = false;
      rows.set(keyOf(m), m);
    }
    s.mails = [...rows.values()].sort(
      (a, b) => b.timestampMs - a.timestampMs || b.id - a.id,
    );
    if (s.kind === 1 && s.filter === "cloud") {
      mergePool(
        "sent",
        res.mails.filter((m) => m.source === "cloud"),
      );
    } else {
      mergePool("inbox", s.mails);
    }

    // Refresh activeMail reference if updated in-place.
    if (s.activeMail) {
      const updated = s.mails.find((x) => keyOf(x) === keyOf(s.activeMail!));
      if (updated) s.activeMail = updated;
    } else {
      const remembered = lastSelectedByScope[listScopeKey()];
      if (remembered) {
        const hit = visible.value.find((x) => keyOf(x) === remembered);
        if (hit) {
          s.selected = remembered;
          s.activeMail = hit;
        }
      }
    }

    s.usingCache = allConnectedFailed && s.mails.length > 0;
    if (!allConnectedFailed) s.lastSyncedAt = Date.now();
    if (scope !== "temp" && (!append || !cloudFailed)) {
      if (!cloudFailed && res.cloudAccounts.length) {
        s.accounts = res.cloudAccounts;
      }
      s.cursor = res.cloudCursorId;
      s.more = res.cloudHasMore;
      s.total = res.cloudTotal;
    }
    if (s.cfg.tempMail && res.tempMailboxes.length) {
      s.cfg.tempMail.mailboxes = res.tempMailboxes;
    }
    if (
      !append &&
      !s.serverSearch &&
      s.kind === 0 &&
      s.account === null &&
      scope === "all"
    ) {
      void refreshCacheStats();
    }
    if (
      !append &&
      !s.serverSearch &&
      s.kind === 0 &&
      scope !== "temp" &&
      s.cfg.cloudMail
    ) {
      void refreshSentHistory();
    }
  } catch (e) {
    if (ticket === generation) {
      s.initialSyncDone = true;
      if (s.mails.length) s.usingCache = true;
      notify(String(e), "error");
    }
  } finally {
    if (ticket === generation) s.loading = false;
  }
}

export function mergeIncomingMails(incoming: UnifiedMail[]) {
  if (!incoming.length || s.onboarding) return;
  if (s.filter === "cloud" && s.kind === 1) return;
  if (s.serverSearch) return;

  const rows = new Map<string, UnifiedMail>();
  for (const m of s.mails) rows.set(keyOf(m), m);
  let added = 0;
  for (const m of incoming) {
    if (
      m.source === "cloud" &&
      s.filter === "cloud" &&
      s.account !== null &&
      m.accountId !== s.account
    ) {
      continue;
    }
    const k = keyOf(m);
    if (!rows.has(k)) added++;
    if (localRead.has(k)) m.unread = false;
    rows.set(k, m);
  }
  if (added === 0) return;
  s.mails = [...rows.values()].sort(
    (a, b) => b.timestampMs - a.timestampMs || b.id - a.id,
  );
  mergePool("inbox", incoming);
  s.usingCache = false;
  s.lastSyncedAt = Date.now();
  if (incoming.some((m) => m.source === "cloud")) {
    s.total += incoming.filter((m) => m.source === "cloud").length;
  }
  void refreshCacheStats();
}

export const visible = computed(() => {
  const starSet = s.filter === "starred" ? new Set(s.starredKeys) : null;
  const list = s.mails.filter((m) => {
    if (s.unreadOnly && !m.unread) return false;
    if (starSet) {
      if (!starSet.has(keyOf(m))) return false;
    } else if (s.filter !== "all" && s.filter !== m.source) {
      return false;
    }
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
  });
  return s.sortAsc ? [...list].reverse() : list;
});

export const starredCount = computed(() => {
  if (!s.starredKeys.length) return 0;
  const set = new Set(s.starredKeys);
  return s.mails.reduce((n, m) => n + (set.has(keyOf(m)) ? 1 : 0), 0);
});

export function isStarred(m: UnifiedMail): boolean {
  return s.starredKeys.includes(keyOf(m));
}

export function toggleStar(m: UnifiedMail) {
  const k = keyOf(m);
  if (s.starredKeys.includes(k)) {
    s.starredKeys = s.starredKeys.filter((x) => x !== k);
    notify("已取消收藏");
  } else {
    s.starredKeys = [k, ...s.starredKeys];
    notify("已加入收藏夹");
  }
  const owner = ownerScopeKey();
  starredStore[owner] = s.starredKeys.slice(0, 500);
  saveStarredStore(starredStore);
}

export const visibleUnreadCount = computed(
  () => visible.value.filter((m) => m.unread).length,
);

export const checkedMails = computed(() => {
  if (!s.checkedKeys.length) return [];
  const set = new Set(s.checkedKeys);
  return visible.value.filter((m) => set.has(keyOf(m)));
});

// Decoupled reading state: auto-read or filter narrowing never kicks user out of an open email.
export const selected = computed(() => {
  if (s.selected) {
    const inList = visible.value.find((m) => keyOf(m) === s.selected);
    if (inList) return inList;
  }
  return s.activeMail ?? undefined;
});

function mergePool(target: "inbox" | "sent", items: UnifiedMail[]) {
  if (!items.length) return;
  const rows = new Map<string, UnifiedMail>();
  for (const m of target === "sent" ? s.sentPool : s.inboxPool) {
    if (target === "sent" && m.id < 0 && items.some((x) => x.id > 0)) continue;
    rows.set(keyOf(m), m);
  }
  for (const m of items) rows.set(keyOf(m), m);
  const sorted = [...rows.values()].sort(
    (a, b) => b.timestampMs - a.timestampMs || b.id - a.id,
  );
  if (target === "sent") s.sentPool = sorted.slice(0, 120);
  else s.inboxPool = sorted.slice(0, 260);
}

export async function refreshSentHistory(force = false) {
  if (!isTauri() || !s.cfg.cloudMail) return;
  const now = Date.now();
  if (!force && now - lastSentFetchAt < 30_000) return;
  lastSentFetchAt = now;
  try {
    const res = await api.inbox({
      cloudAccountId: null,
      cloudType: 1,
      cloudCursorId: 0,
      searchText: "",
      scope: "cloud",
      tempAddress: null,
    });
    const sent = res.mails.filter((m) => m.source === "cloud");
    if (sent.length) mergePool("sent", sent);
  } catch {
    // Silent background enhancement for two-way conversation view.
  }
}

export function extractEmailAddr(raw: string): string {
  const s0 = raw.trim();
  if (!s0) return "";
  const angle = /<([^<>\s]+@[^<>\s]+)>/.exec(s0);
  if (angle) return angle[1].toLowerCase();
  const token = /[a-z0-9._%+-]+@[a-z0-9.-]+\.[a-z]{2,}/i.exec(s0);
  return token ? token[0].toLowerCase() : s0.toLowerCase();
}

export function isOutgoingMail(m: UnifiedMail): boolean {
  if (m.source !== "cloud") return false;
  const k = keyOf(m);
  if (s.sentPool.some((x) => keyOf(x) === k)) return true;
  if (s.filter === "cloud" && s.kind === 1) return true;
  const own = new Set(s.accounts.map((a) => a.email.toLowerCase()));
  if (!own.size) return false;
  const from = extractEmailAddr(m.senderAddress);
  const to = extractEmailAddr(m.recipient);
  return own.has(from) && Boolean(to) && !own.has(to);
}

export function peerAddressOf(m: UnifiedMail): string {
  return isOutgoingMail(m)
    ? extractEmailAddr(m.recipient) || extractEmailAddr(m.senderAddress)
    : extractEmailAddr(m.senderAddress) || extractEmailAddr(m.recipient);
}

export function ownAddressOf(m: UnifiedMail): string {
  if (m.source === "temp") return (m.tempAddress || "").toLowerCase();
  if (m.accountId !== null) {
    const acc = s.accounts.find((a) => a.accountId === m.accountId);
    if (acc) return acc.email.toLowerCase();
  }
  return isOutgoingMail(m)
    ? extractEmailAddr(m.senderAddress)
    : extractEmailAddr(m.recipient);
}

export interface ThreadMessage {
  mail: UnifiedMail;
  direction: "in" | "out";
}

// Strict alias-scoped conversation thread: same peer AND same own alias never cross-contaminate.
export const conversationThread = computed<ThreadMessage[]>(() => {
  const cur = selected.value;
  if (!cur) return [];
  const curDir: "in" | "out" = isOutgoingMail(cur) ? "out" : "in";
  if (s.readerMode === "single") {
    return [{ mail: cur, direction: curDir }];
  }
  const peer = peerAddressOf(cur);
  const curOwn = ownAddressOf(cur);
  const sentKeys = new Set(s.sentPool.map(keyOf));
  const map = new Map<string, ThreadMessage>();

  const consider = (mail: UnifiedMail, forcedDir?: "in" | "out") => {
    if (mail.source !== cur.source) return;
    if (cur.source === "temp" && mail.tempAddress !== cur.tempAddress) return;
    const k = keyOf(mail);
    const dir: "in" | "out" =
      forcedDir ?? (sentKeys.has(k) || isOutgoingMail(mail) ? "out" : "in");
    const mailPeer =
      dir === "out"
        ? extractEmailAddr(mail.recipient) ||
          extractEmailAddr(mail.senderAddress)
        : extractEmailAddr(mail.senderAddress) ||
          extractEmailAddr(mail.recipient);
    const mailOwn = ownAddressOf(mail);
    if (k !== keyOf(cur)) {
      if (!peer || mailPeer !== peer) return;
      if (curOwn && mailOwn && mailOwn !== curOwn) return;
    }
    if (!map.has(k) || dir === "out") {
      map.set(k, { mail, direction: dir });
    }
  };

  for (const m of s.inboxPool) consider(m, "in");
  for (const m of s.mails) consider(m);
  for (const m of s.sentPool) consider(m, "out");
  consider(cur, curDir);

  return [...map.values()].sort(
    (a, b) => a.mail.timestampMs - b.mail.timestampMs || a.mail.id - b.mail.id,
  );
});

let autoReadTimer: ReturnType<typeof setTimeout> | undefined;
watch(
  () => selected.value,
  (mail) => {
    clearTimeout(autoReadTimer);
    if (!mail || !mail.unread || !isTauri()) return;
    const targetKey = keyOf(mail);
    autoReadTimer = setTimeout(() => {
      const cur = selected.value;
      if (!cur || keyOf(cur) !== targetKey || !cur.unread) return;
      void api
        .read(cur.source, cur.id, cur.tempAddress)
        .then(() => {
          cur.unread = false;
          if (cur.source === "temp") localRead.add(targetKey);
        })
        .catch(() => {
          // Silent on auto-read; user can still click manual mark-read.
        });
    }, 900);
  },
);

export const unreadCounts = computed(() => {
  let cloud = 0,
    temp = 0;
  const byAccount: Record<number, number> = {};
  const byTemp: Record<string, number> = {};
  for (const m of s.mails) {
    if (!m.unread) continue;
    if (m.source === "cloud") {
      cloud++;
      if (m.accountId !== null) {
        byAccount[m.accountId] = (byAccount[m.accountId] ?? 0) + 1;
      }
    } else {
      temp++;
      if (m.tempAddress) {
        byTemp[m.tempAddress] = (byTemp[m.tempAddress] ?? 0) + 1;
      }
    }
  }
  return { all: cloud + temp, cloud, temp, byAccount, byTemp };
});

export function filter(
  f: Filter,
  account: number | null = null,
  address = "",
  kind: 0 | 1 = 0,
) {
  s.menu = false;
  s.batchMode = false;
  s.checkedKeys = [];
  if (
    (f === "cloud" && !s.cfg.cloudMail) ||
    (f === "temp" && !s.cfg.tempMail)
  ) {
    s.settingsEditTarget = f;
    s.settingsTab = "connections";
    s.settings = true;
    return;
  }
  const prevScope = listScopeKey();
  if (s.selected) lastSelectedByScope[prevScope] = s.selected;

  const sameCloudQuery =
    s.filter === f && s.account === account && s.kind === kind;
  s.filter = f;
  s.account = account;
  s.address = address;
  s.kind = kind;

  const remembered = lastSelectedByScope[listScopeKey()] || "";
  const hit = remembered
    ? visible.value.find((x) => keyOf(x) === remembered) ?? null
    : null;
  s.selected = hit ? remembered : "";
  s.activeMail = hit;

  if (!s.onboarding) {
    if (f === "starred" && s.mails.length) {
      return;
    }
    if (f === "temp" && address && s.mails.some((m) => m.tempAddress === address)) {
      void refresh(false, "temp");
      return;
    }
    if (!sameCloudQuery) {
      changeListScope();
    } else {
      void refresh();
    }
  }
}

export function changeListScope() {
  searchSeed = [];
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
  searchSeed = s.search.trim()
    ? visible.value.filter((m) => m.source === "cloud")
    : [];
  s.serverSearch = s.search.trim();
  void refresh();
}

export async function prefs(change: Partial<Preferences>) {
  const {
    theme,
    closeToTray,
    blockRemoteImages,
    listPaneWidth,
    dnd,
    globalShortcutEnabled,
    autostart,
    tempPollSeconds,
    showNotificationDetails,
    tempSessionOnlyCache,
  } = s.cfg;
  const next: Preferences = {
    theme,
    closeToTray,
    blockRemoteImages,
    listPaneWidth,
    dnd,
    globalShortcutEnabled,
    autostart,
    tempPollSeconds,
    showNotificationDetails,
    tempSessionOnlyCache,
    ...change,
  };
  await api.preferences(next);
  Object.assign(s.cfg, next);
  if (change.tempSessionOnlyCache !== undefined) {
    void refreshCacheStats();
  }
}

export async function toggleDnd(enabled: boolean) {
  await api.toggleDnd(enabled);
  s.cfg.dnd = enabled;
  s.syncStatus.dnd = enabled;
}

export function openCompose(preset?: Partial<ComposeDraft>) {
  if (!s.cfg.cloudMail) {
    s.settingsEditTarget = "cloud";
    s.settingsTab = "connections";
    s.settings = true;
    return;
  }
  const fallbackAccount =
    preset?.accountId !== undefined
      ? preset.accountId
      : s.account ?? s.accounts[0]?.accountId ?? null;
  s.menu = false;
  s.compose = {
    accountId: fallbackAccount,
    sendType: preset?.sendType ?? "",
    replyEmailId: preset?.replyEmailId ?? null,
    to: preset?.to ?? "",
    cc: preset?.cc ?? "",
    bcc: preset?.bcc ?? "",
    subject: preset?.subject ?? "",
    text: preset?.text ?? "",
    dirty: false,
  };
}

export function closeCompose(force = false) {
  if (!s.compose) return;
  if (
    !force &&
    (s.compose.to.trim() || s.compose.subject.trim() || s.compose.text.trim())
  ) {
    ask("放弃当前正在撰写的邮件草稿？", async () => {
      s.compose = null;
    });
    return;
  }
  s.compose = null;
}

export const requestCloseCompose = () => closeCompose(false);

export interface SendResult {
  ok: boolean;
  uncertain: boolean;
}

export async function sendEmail(args: SendEmailArgs): Promise<SendResult> {
  if (s.sending) return { ok: false, uncertain: false };
  s.sending = true;
  s.uncertainSend = "";
  try {
    const sent = await api.sendCloudEmail(args);
    notify(args.sendType === "reply" ? "邮局已受理回复" : "邮局已受理发信");
    const acc = s.accounts.find((a) => a.accountId === args.accountId);
    const optimistic: UnifiedMail = {
      ...sent,
      source: "cloud",
      id: sent.id > 0 ? sent.id : -Date.now(),
      accountId: sent.accountId ?? args.accountId,
      sender: sent.sender || args.name || acc?.name || acc?.email || "我",
      senderAddress: sent.senderAddress || acc?.email || "",
      recipient: sent.recipient || args.to.join(", "),
      subject: sent.subject || args.subject,
      text: sent.text || args.text,
      unread: false,
      date: sent.date || new Date().toISOString(),
      timestampMs: sent.timestampMs > 0 ? sent.timestampMs : Date.now(),
    };
    mergePool("sent", [optimistic]);
    if (s.filter === "cloud" && s.kind === 1 && optimistic.id > 0) {
      const rows = new Map<string, UnifiedMail>();
      rows.set(keyOf(optimistic), optimistic);
      for (const m of s.mails) rows.set(keyOf(m), m);
      s.mails = [...rows.values()].sort(
        (a, b) => b.timestampMs - a.timestampMs || b.id - a.id,
      );
    }
    setTimeout(() => void refreshSentHistory(true), 1200);
    return { ok: true, uncertain: false };
  } catch (e) {
    const msg = String(e);
    const uncertain = /超时|timeout|中断|连接失败|network/i.test(msg);
    if (uncertain) {
      s.uncertainSend =
        "发送请求超时或连接中断，邮局可能已受理。已保留草稿，请先查看「已发送」避免重复发信。";
      notify("发送结果待确认，已保留草稿，请先检查「已发送」", "error");
    } else {
      notify(msg, "error");
    }
    return { ok: false, uncertain };
  } finally {
    s.sending = false;
  }
}

export function ask(
  title: string,
  fn: () => Promise<void>,
  opts?: Partial<Pick<ConfirmDialog, "confirmLabel" | "secondaryLabel" | "secondaryAction">>,
) {
  s.menu = false;
  s.confirm = { title, action: fn, ...opts };
}

export async function confirmAction() {
  const confirm = s.confirm;
  s.confirm = null;
  if (confirm) await action(confirm.action);
}

export async function confirmSecondaryAction() {
  const confirm = s.confirm;
  s.confirm = null;
  if (confirm?.secondaryAction) await action(confirm.secondaryAction);
}

export function destroy(address: string, localOnly = false) {
  if (localOnly) {
    ask(
      `仅从本机移除 ${address} 的本地凭证与缓存？（不会调用远端销毁接口）`,
      async () => {
        await api.destroy(address, true);
        if (s.address === address) s.address = "";
        if (s.activeMail?.tempAddress === address) selectMail(null);
        await loadConfig();
        await refresh(false, "temp");
        notify("已从本机移除该临时邮箱");
      },
      { confirmLabel: "仅从本机移除" },
    );
    return;
  }
  ask(`销毁 ${address}？服务器上的邮箱和本地凭证将被移除。`, async () => {
    try {
      await api.destroy(address, false);
      if (s.address === address) s.address = "";
      if (s.activeMail?.tempAddress === address) selectMail(null);
      await loadConfig();
      await refresh(false, "temp");
      notify("临时邮箱已销毁");
    } catch (e) {
      const msg = String(e);
      if (msg.startsWith("SITE_AUTH:")) {
        ask(
          msg.replace("SITE_AUTH:", "").trim(),
          async () => {
            openConnectTarget("temp");
          },
          {
            confirmLabel: "去更新站点密码",
            secondaryLabel: "仅从本机移除",
            secondaryAction: async () => {
              await api.destroy(address, true);
              if (s.address === address) s.address = "";
              await loadConfig();
              await refresh(false, "temp");
              notify("已从本机移除该临时邮箱");
            },
          },
        );
      } else if (msg.startsWith("JWT_AUTH:")) {
        ask(
          msg.replace("JWT_AUTH:", "").trim(),
          async () => {
            s.boxDialog = "import";
          },
          {
            confirmLabel: "重新导入凭证",
            secondaryLabel: "仅从本机移除",
            secondaryAction: async () => {
              await api.destroy(address, true);
              if (s.address === address) s.address = "";
              await loadConfig();
              await refresh(false, "temp");
              notify("已从本机移除该临时邮箱");
            },
          },
        );
      } else {
        throw e;
      }
    }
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
    s.settingsEditTarget = "temp";
    s.settingsTab = "connections";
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
    s.menu = false;
    await loadConfig();
    s.filter = "temp";
    s.address = box.address;
    selectMail(null);
    notify(
      jwt === undefined
        ? `已创建并复制 ${box.address}`
        : `已导入 ${box.address}`,
    );
    await refresh(false, "temp");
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
  selectMail(list[nextIdx]);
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
    const targetKey = keyOf(m);
    const list = visible.value;
    const idx = list.findIndex((row) => keyOf(row) === targetKey);
    const nextRow = list[idx + 1] ?? list[idx - 1] ?? null;
    await api.delete(m.source, m.id, m.tempAddress);
    searchSeed = searchSeed.filter((row) => keyOf(row) !== targetKey);
    s.mails = s.mails.filter((row) => keyOf(row) !== targetKey);
    s.inboxPool = s.inboxPool.filter((row) => keyOf(row) !== targetKey);
    s.sentPool = s.sentPool.filter((row) => keyOf(row) !== targetKey);
    s.checkedKeys = s.checkedKeys.filter((k) => k !== targetKey);
    if (s.activeMail && keyOf(s.activeMail) === targetKey) {
      selectMail(nextRow);
    } else if (s.selected === targetKey) {
      selectMail(nextRow);
    }
    notify("邮件已删除");
    void refresh(false, m.source);
  });
}

let lastCheckedKey = "";

export function toggleBatchMode() {
  if (s.batchMode) {
    exitBatchMode();
  } else {
    s.batchMode = true;
    s.checkedKeys = [];
    lastCheckedKey = "";
  }
}

export function exitBatchMode() {
  s.batchMode = false;
  s.checkedKeys = [];
  lastCheckedKey = "";
}

export function toggleCheckMail(key: string, range = false) {
  if (!s.batchMode) s.batchMode = true;
  const list = visible.value.map(keyOf);
  if (range && lastCheckedKey && list.includes(lastCheckedKey)) {
    const a = list.indexOf(lastCheckedKey);
    const b = list.indexOf(key);
    if (a !== -1 && b !== -1) {
      const [lo, hi] = a < b ? [a, b] : [b, a];
      const next = new Set(s.checkedKeys);
      for (let i = lo; i <= hi; i++) next.add(list[i]);
      s.checkedKeys = [...next];
      lastCheckedKey = key;
      return;
    }
  }
  const idx = s.checkedKeys.indexOf(key);
  if (idx >= 0) {
    s.checkedKeys = s.checkedKeys.filter((k) => k !== key);
  } else {
    s.checkedKeys = [...s.checkedKeys, key];
  }
  lastCheckedKey = key;
}

export function toggleCheckAllVisible() {
  const keys = visible.value.map(keyOf);
  if (!keys.length) return;
  const allSelected =
    keys.length > 0 && keys.every((k) => s.checkedKeys.includes(k));
  s.checkedKeys = allSelected ? [] : keys;
}

async function runChunked<T>(
  items: T[],
  concurrency: number,
  worker: (item: T) => Promise<void>,
) {
  let ok = 0;
  const failedItems: { item: T; reason: string }[] = [];
  for (let i = 0; i < items.length; i += concurrency) {
    const chunk = items.slice(i, i + concurrency);
    const results = await Promise.allSettled(chunk.map(worker));
    results.forEach((r, idx) => {
      if (r.status === "fulfilled") ok++;
      else failedItems.push({ item: chunk[idx], reason: String(r.reason) });
    });
  }
  return { ok, failed: failedItems.length, failedItems };
}

export async function batchMarkRead(targets?: UnifiedMail[]) {
  if (s.batchBusy) return;
  const unread = (targets ?? checkedMails.value).filter((m) => m.unread);
  if (!unread.length) {
    notify("所选邮件均已读");
    return;
  }
  s.batchBusy = true;
  try {
    const { ok, failed } = await runChunked(unread, 5, async (m) => {
      await api.read(m.source, m.id, m.tempAddress);
      m.unread = false;
      if (m.source === "temp") localRead.add(keyOf(m));
    });
    if (failed === 0) notify(`已将 ${ok} 封邮件标为已读`);
    else notify(`已标已读 ${ok} 封，${failed} 封失败`, "error");
    if (!targets) exitBatchMode();
  } finally {
    s.batchBusy = false;
  }
}

export function markAllVisibleRead() {
  const unread = visible.value.filter((m) => m.unread);
  if (!unread.length) return;
  void batchMarkRead(unread);
}

export function batchDelete() {
  const targets = checkedMails.value;
  if (!targets.length || s.batchBusy) return;
  ask(
    `确认批量删除选中的 ${targets.length} 封邮件？此操作不可撤销。`,
    async () => {
      s.batchBusy = true;
      const removed = new Set<string>();
      try {
        const { ok, failed } = await runChunked(targets, 5, async (m) => {
          await api.delete(m.source, m.id, m.tempAddress);
          removed.add(keyOf(m));
        });
        if (removed.size) {
          searchSeed = searchSeed.filter((r) => !removed.has(keyOf(r)));
          s.mails = s.mails.filter((r) => !removed.has(keyOf(r)));
          s.inboxPool = s.inboxPool.filter((r) => !removed.has(keyOf(r)));
          s.sentPool = s.sentPool.filter((r) => !removed.has(keyOf(r)));
          if (
            removed.has(s.selected) ||
            (s.activeMail && removed.has(keyOf(s.activeMail)))
          ) {
            selectMail(visible.value[0] ?? null);
          }
        }
        exitBatchMode();
        if (failed === 0) notify(`已删除 ${ok} 封邮件`);
        else notify(`已删除 ${ok} 封，${failed} 封失败`, "error");
        void refresh();
      } finally {
        s.batchBusy = false;
      }
    },
  );
}

export function destroyAllTempMailboxes() {
  const boxes = [...(s.cfg.tempMail?.mailboxes ?? [])];
  if (!boxes.length || s.busy) return;
  ask(
    `销毁全部 ${boxes.length} 个本地临时邮箱？仅服务端确认销毁的地址会移除本地凭证。`,
    async () => {
      s.busy = true;
      try {
        const { ok, failed, failedItems } = await runChunked(
          boxes,
          4,
          async (b) => {
            await api.destroy(b.address, false);
          },
        );
        s.address = "";
        await loadConfig();
        await refresh(false, "temp");
        if (failed === 0) {
          notify(`已销毁全部 ${ok} 个临时邮箱`);
        } else {
          const names = failedItems
            .slice(0, 3)
            .map((x) => x.item.address)
            .join("、");
          const suffix = failedItems.length > 3 ? " 等" : "";
          notify(
            `已销毁 ${ok} 个，${failed} 个失败（${names}${suffix}），失败项已保留本地凭证`,
            "error",
          );
        }
      } finally {
        s.busy = false;
      }
    },
  );
}

export function forwardMail(m: UnifiedMail) {
  const cleanSubj = (m.subject || "").trim();
  const subject = !cleanSubj
    ? "Fwd: (无主题)"
    : /^fwd:/i.test(cleanSubj)
      ? cleanSubj
      : `Fwd: ${cleanSubj}`;
  const header = [
    "",
    "---------- 转发邮件 ----------",
    `发件人: ${sender(m)}${m.senderAddress ? ` <${m.senderAddress}>` : ""}`,
    m.recipient ? `收件人: ${m.recipient}` : "",
    m.date ? `时间: ${m.date}` : "",
    `主题: ${cleanSubj || "无主题"}`,
    "",
    m.text || preview(m) || "",
  ]
    .filter((line, i) => i === 0 || i === 6 || line !== "")
    .join("\n");
  openCompose({
    accountId: m.source === "cloud" ? m.accountId : null,
    sendType: "",
    replyEmailId: null,
    to: "",
    subject,
    text: header,
  });
}
