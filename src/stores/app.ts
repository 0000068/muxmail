import { computed, reactive, watch } from "vue";
import { isTauri } from "@tauri-apps/api/core";
import { api } from "../api/ipc";
import {
  codeOf,
  emailDomain,
  isSendFailed,
  keyOf,
  preview,
  sender,
  sendStatusLabel,
} from "../mail-format";
import { extractSanitizedPlainText } from "../safe-mail";
import type {
  Account,
  ComposeDraft,
  ComposeSubmitSnapshot,
  FetchScope,
  Filter,
  GuideTab,
  Inbox,
  MailDirection,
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

export const APP_VERSION = "1.10.4";

const STARRED_STORAGE_KEY = "muxmail:starred:v3";
const LEGACY_STARRED_V2_KEY = "muxmail:starred:v2";
const LEGACY_STARRED_V1_KEY = "muxmail:starred:v1";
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
    const v2 = localStorage.getItem(LEGACY_STARRED_V2_KEY);
    if (v2) {
      const parsed = JSON.parse(v2);
      if (parsed && typeof parsed === "object" && !Array.isArray(parsed)) {
        const migrated: Record<string, string[]> = {};
        for (const [k, keys] of Object.entries(parsed)) {
          if (!Array.isArray(keys)) continue;
          const clean = keys.filter((x): x is string => typeof x === "string");
          const [cloudPart, tempPart] = k.split("::");
          if (cloudPart) {
            const cKeys = clean.filter((x) => x.startsWith('["cloud",'));
            if (cKeys.length) {
              migrated[`cloud:${cloudPart}`] = [
                ...(migrated[`cloud:${cloudPart}`] ?? []),
                ...cKeys,
              ];
            }
          }
          if (tempPart) {
            const tKeys = clean.filter((x) => x.startsWith('["temp",'));
            if (tKeys.length) {
              migrated[`temp:${tempPart}`] = [
                ...(migrated[`temp:${tempPart}`] ?? []),
                ...tKeys,
              ];
            }
          }
        }
        return migrated;
      }
    }
    const v1 = localStorage.getItem(LEGACY_STARRED_V1_KEY);
    if (v1) {
      const arr = JSON.parse(v1);
      if (Array.isArray(arr)) {
        return {
          _legacy: arr.filter((x): x is string => typeof x === "string"),
        };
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
    localStorage.removeItem(LEGACY_STARRED_V2_KEY);
    localStorage.removeItem(LEGACY_STARRED_V1_KEY);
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
  cloudDecryptError: null,
  tempDecryptError: null,
  cloudMail: null,
  tempMail: null,
  cloudEpoch: 0,
  tempEpoch: 0,
};

const defaultSyncStatus: SyncStatus = {
  cloudMode: "idle",
  cloudDetail: "",
  cloudLastOkMs: 0,
  cloudWsAliveMs: 0,
  cloudLastError: "",
  cloudNextRetryMs: 0,
  tempMode: "idle",
  tempLastOkMs: 0,
  tempLastError: "",
  tempNextRetryMs: 0,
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
  starredPool: [] as UnifiedMail[],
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
  loadingCloud: false,
  loadingTemp: false,
  batchMode: false,
  checkedKeys: [] as string[],
  starredKeys: [] as string[],
  quickDrafts: {} as Record<string, string>,
  quickDraftRevs: {} as Record<string, number>,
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
  cacheWarning: "",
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
  composeMinimized: false,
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
const menuDismissers = new Set<() => boolean>();
let starredStore = loadStarredStore();
let searchSeed: UnifiedMail[] = [];
let generation = 0,
  sentFetchGen = 0,
  draftSeq = 0,
  lastSentFetchAt = 0,
  initializing = false,
  timer: ReturnType<typeof setTimeout>;
let pendingIncoming: { guard: SourceGuard; mails: UnifiedMail[] }[] = [];
let pendingTrayFilter: Filter | null = null;

export interface SourceGuard {
  cloudOwner: string | null;
  cloudEpoch: number | null;
  tempOwner: string | null;
  tempEpoch: number | null;
}

export function rawCloudOwner(): string | null {
  return s.cfg.cloudMail
    ? `${s.cfg.cloudMail.url.trim().toLowerCase()}|${s.cfg.cloudMail.email.trim().toLowerCase()}`
    : null;
}

export function rawTempOwner(): string | null {
  return s.cfg.tempMail ? s.cfg.tempMail.url.trim().toLowerCase() : null;
}

export function captureSourceGuard(): SourceGuard {
  return {
    cloudOwner: rawCloudOwner(),
    cloudEpoch: s.cfg.cloudEpoch ?? null,
    tempOwner: rawTempOwner(),
    tempEpoch: s.cfg.tempEpoch ?? null,
  };
}

export function sourceIdentity(
  source: Source,
  guard?: SourceGuard,
): { owner: string | null; epoch: number | null } {
  const g = guard ?? captureSourceGuard();
  return source === "cloud"
    ? { owner: g.cloudOwner, epoch: g.cloudEpoch }
    : { owner: g.tempOwner, epoch: g.tempEpoch };
}

export function isSourceGuardValid(guard: SourceGuard, source: Source): boolean {
  if (source === "cloud") {
    const curOwner = rawCloudOwner();
    if (!guard.cloudOwner || guard.cloudOwner !== curOwner) return false;
    const curEpoch = s.cfg.cloudEpoch ?? null;
    if (guard.cloudEpoch !== null && curEpoch !== null && guard.cloudEpoch !== curEpoch) {
      return false;
    }
    return true;
  }
  const curOwner = rawTempOwner();
  if (!guard.tempOwner || guard.tempOwner !== curOwner) return false;
  const curEpoch = s.cfg.tempEpoch ?? null;
  if (guard.tempEpoch !== null && curEpoch !== null && guard.tempEpoch !== curEpoch) {
    return false;
  }
  return true;
}

export function cloudOwnerKey(): string {
  const raw = rawCloudOwner();
  return raw ? `cloud:${raw}` : "";
}

export function tempOwnerKey(): string {
  const raw = rawTempOwner();
  return raw ? `temp:${raw}` : "";
}

export function ownerScopeKey(): string {
  return `${cloudOwnerKey()}::${tempOwnerKey()}` || "_none";
}

function isTempAddressKey(k: string, address: string): boolean {
  try {
    const parsed = JSON.parse(k);
    return Array.isArray(parsed) && parsed[0] === "temp" && parsed[1] === address;
  } catch {
    return false;
  }
}

function withDirection(m: UnifiedMail, fallback: MailDirection): UnifiedMail {
  if (m.source === "temp") {
    return m.direction === "incoming" ? m : { ...m, direction: "incoming" };
  }
  const dir: MailDirection =
    m.direction === "incoming" || m.direction === "outgoing"
      ? m.direction
      : fallback;
  const unread = dir === "outgoing" ? false : m.unread;
  if (m.direction === dir && m.unread === unread) return m;
  return { ...m, direction: dir, unread };
}

export function registerMenuDismisser(fn: () => boolean): () => void {
  menuDismissers.add(fn);
  return () => {
    menuDismissers.delete(fn);
  };
}

export function dismissOpenMenus(): boolean {
  let closed = false;
  for (const fn of menuDismissers) {
    if (fn()) closed = true;
  }
  return closed;
}

function pruneStarredKeys(keys: Set<string>) {
  if (!keys.size) return;
  let changed = false;
  for (const bucketKey of Object.keys(starredStore)) {
    const prev = starredStore[bucketKey];
    if (!prev?.length) continue;
    const next = prev.filter((k) => !keys.has(k));
    if (next.length !== prev.length) {
      starredStore[bucketKey] = next;
      changed = true;
    }
  }
  if (changed) {
    saveStarredStore(starredStore);
    syncStarredForOwner();
  }
}

export function clearLocalStarredAndUiPrefs() {
  starredStore = {};
  saveStarredStore({});
  s.starredKeys = [];
  s.starredPool = [];
  try {
    localStorage.removeItem(READER_MODE_STORAGE_KEY);
  } catch {
    // Ignore storage issues.
  }
}

function setMailReadLocally(targetKey: string, source: Source) {
  if (source === "temp") localRead.add(targetKey);
  for (const pool of [s.mails, s.inboxPool, s.sentPool, s.starredPool]) {
    for (const row of pool) {
      if (keyOf(row) === targetKey && row.unread) {
        row.unread = false;
      }
    }
  }
  if (s.activeMail && keyOf(s.activeMail) === targetKey && s.activeMail.unread) {
    s.activeMail.unread = false;
  }
}

export function handleCacheWarning(message: string) {
  s.cacheWarning = message;
}

export function dismissCacheWarning() {
  s.cacheWarning = "";
}

export function handleTrayFilter(f: Filter) {
  if (initializing) {
    pendingTrayFilter = f;
    return;
  }
  if (!s.onboarding) {
    s.settings = false;
    s.boxDialog = "";
    s.guide = false;
    filter(f);
  }
}

export function downloadCloudAttachment(key: string, filename: string) {
  const { owner, epoch } = sourceIdentity("cloud");
  return api.download(key, filename, owner, epoch);
}

function listScopeKey(): string {
  return `${ownerScopeKey()}|${s.filter}|${s.kind}|${s.account ?? ""}|${s.address}`;
}

function syncStarredForOwner() {
  const cKey = cloudOwnerKey();
  const tKey = tempOwnerKey();
  if (starredStore._legacy && (cKey || tKey)) {
    const leg = starredStore._legacy;
    if (cKey) {
      const cStars = leg.filter((x) => x.startsWith('["cloud",'));
      if (cStars.length) starredStore[cKey] = [...new Set([...(starredStore[cKey] ?? []), ...cStars])];
    }
    if (tKey) {
      const tStars = leg.filter((x) => x.startsWith('["temp",'));
      if (tStars.length) starredStore[tKey] = [...new Set([...(starredStore[tKey] ?? []), ...tStars])];
    }
    delete starredStore._legacy;
    saveStarredStore(starredStore);
  }
  const combined = new Set<string>();
  if (cKey) {
    for (const k of starredStore[cKey] ?? []) combined.add(k);
  }
  if (tKey) {
    for (const k of starredStore[tKey] ?? []) combined.add(k);
  }
  s.starredKeys = [...combined];
  s.starredPool = s.starredPool.filter((m) => combined.has(keyOf(m)));
}

function upsertStarredSnapshots(items: UnifiedMail[]) {
  if (!s.starredKeys.length || !items.length) return;
  const starSet = new Set(s.starredKeys);
  const map = new Map<string, UnifiedMail>();
  for (const m of s.starredPool) {
    if (starSet.has(keyOf(m))) map.set(keyOf(m), m);
  }
  let changed = false;
  for (const m of items) {
    const k = keyOf(m);
    if (starSet.has(k)) {
      map.set(k, m);
      changed = true;
    }
  }
  if (changed) {
    s.starredPool = [...map.values()].sort(
      (a, b) => b.timestampMs - a.timestampMs || b.id - a.id,
    );
  }
}

export function setQuickDraft(draftKey: string, val: string) {
  if (!draftKey) return;
  s.quickDraftRevs[draftKey] = (s.quickDraftRevs[draftKey] ?? 0) + 1;
  if (!val) delete s.quickDrafts[draftKey];
  else s.quickDrafts[draftKey] = val;
}

export function clearQuickDraftIfUnchanged(draftKey: string, expectedRev: number) {
  if ((s.quickDraftRevs[draftKey] ?? 0) === expectedRev) {
    delete s.quickDrafts[draftKey];
  }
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
  s.startupError = s.cfg.startupError || "";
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

// Lightweight stats query: passes includeMails=false so Rust never clones/serializes 200 mail bodies!
export async function refreshCacheStats() {
  if (!isTauri()) return;
  try {
    const cached = await api.cachedInbox(false);
    s.cacheBytes = cached.cacheBytes;
    s.cacheCount = cached.mailCount ?? cached.mails.length;
    s.cacheUpdatedAt = cached.updatedAtMs;
  } catch {
    // Ignore transient read issues.
  }
}

async function hydrateFromCache() {
  if (!isTauri()) return;
  try {
    const cached = await api.cachedInbox(true);
    s.cacheBytes = cached.cacheBytes;
    s.cacheCount = cached.mailCount ?? cached.mails.length;
    s.cacheUpdatedAt = cached.updatedAtMs;
    if (cached.mails.length && !s.mails.length) {
      const normalized = cached.mails.map((m) => withDirection(m, "incoming"));
      s.mails = normalized;
      s.inboxPool = normalized;
      s.accounts = cached.cloudAccounts;
      s.usingCache = true;
      upsertStarredSnapshots(normalized);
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
  s.cacheWarning = "";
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
  initializing = true;
  pendingIncoming = [];
  pendingTrayFilter = null;
  try {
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
  } finally {
    initializing = false;
    if (pendingIncoming.length && !s.onboarding) {
      const queued = pendingIncoming;
      pendingIncoming = [];
      for (const batch of queued) {
        const validMails = batch.mails.filter((m) =>
          isSourceGuardValid(batch.guard, m.source),
        );
        if (validMails.length) mergeIncomingMails(validMails);
      }
    } else {
      pendingIncoming = [];
    }
    if (pendingTrayFilter) {
      const nextFilter = pendingTrayFilter;
      pendingTrayFilter = null;
      handleTrayFilter(nextFilter);
    }
  }
}

export function resetList() {
  ++generation;
  ++sentFetchGen;
  s.loading = false;
  s.loadingCloud = false;
  s.loadingTemp = false;
  s.usingCache = false;
  s.cacheWarning = "";
  s.initialSyncDone = false;
  s.mails = [];
  s.inboxPool = [];
  s.sentPool = [];
  s.starredPool = [];
  lastSentFetchAt = 0;
  s.selected = "";
  s.activeMail = null;
  s.quickDrafts = {};
  s.quickDraftRevs = {};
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
  pendingIncoming = [];
  for (const k of Object.keys(lastSelectedByScope))
    delete lastSelectedByScope[k];
  searchSeed = [];
}

export async function connectionChanged() {
  const prevCloudOwner = rawCloudOwner();
  const prevCloudEpoch = s.cfg.cloudEpoch ?? null;
  const savedQuickDrafts = { ...s.quickDrafts };
  const savedQuickDraftRevs = { ...s.quickDraftRevs };
  resetList();
  await loadConfig();
  await loadSyncStatus();
  await refreshCacheStats();

  const curCloudOwner = rawCloudOwner();
  const curCloudEpoch = s.cfg.cloudEpoch ?? null;
  const cloudSame =
    Boolean(s.cfg.cloudMail) &&
    prevCloudOwner !== null &&
    prevCloudOwner === curCloudOwner &&
    (prevCloudEpoch === null || curCloudEpoch === null || prevCloudEpoch === curCloudEpoch);

  if (cloudSame) {
    // Only temp mail changed: keep current cloud quick drafts intact.
    s.quickDrafts = savedQuickDrafts;
    s.quickDraftRevs = savedQuickDraftRevs;
  }
  // Always isolate full compose draft when Cloud Mail disconnected, switched account, or rotated epoch.
  if (s.compose && !isComposeOwnerCurrent(s.compose)) {
    s.compose = null;
    s.composeMinimized = false;
  }

  if (s.cfg.needsOnboarding) {
    s.onboardingRevision++;
    s.filter = "all";
    s.onboarding = true;
    s.settings = false;
    s.menu = false;
    s.compose = null;
    s.composeMinimized = false;
  } else if (!s.onboarding) await refresh();
}

export async function enter() {
  s.onboarding = false;
  await refresh();
}

function currentFetchScope(append: boolean): FetchScope {
  if (append) return "cloud";
  if (s.filter === "temp") return "temp";
  if (s.filter === "cloud") return "cloud";
  return "all";
}

function applyInboxPayload(
  res: Inbox,
  scope: FetchScope,
  append: boolean,
  tempAddr: string | null,
) {
  if (res.cacheWarning) {
    s.cacheWarning = res.cacheWarning;
  } else if (res.cacheWarning === null) {
    s.cacheWarning = "";
  }

  if (scope === "all") {
    s.errors = res.errors;
  } else {
    s.errors = [
      ...s.errors.filter((e) => e.source !== scope),
      ...res.errors,
    ];
  }

  const cloudFailed =
    scope !== "temp" && res.errors.some((e) => e.source === "cloud");
  const tempFailed =
    scope !== "cloud" && res.errors.some((e) => e.source === "temp");

  const isSentPayload = s.kind === 1 && s.filter === "cloud";
  const normalizedIncoming = res.mails.map((m) =>
    withDirection(m, isSentPayload && m.source === "cloud" ? "outgoing" : "incoming"),
  );

  const rows = new Map<string, UnifiedMail>();
  if (s.serverSearch) for (const m of searchSeed) rows.set(keyOf(m), m);
  for (const m of s.mails) {
    const keep =
      (append && m.source === "cloud") ||
      (scope === "cloud" && m.source === "temp") ||
      (scope === "temp" && m.source === "cloud") ||
      (scope === "temp" &&
        tempAddr &&
        m.source === "temp" &&
        m.tempAddress !== tempAddr) ||
      (m.source === "cloud" && cloudFailed) ||
      (m.source === "temp" && tempFailed);
    if (keep) rows.set(keyOf(m), m);
  }
  for (const m of normalizedIncoming) {
    if (localRead.has(keyOf(m))) m.unread = false;
    rows.set(keyOf(m), m);
  }
  s.mails = [...rows.values()].sort(
    (a, b) => b.timestampMs - a.timestampMs || b.id - a.id,
  );
  if (isSentPayload) {
    mergePool(
      "sent",
      normalizedIncoming.filter((m) => m.source === "cloud"),
    );
  } else if (!append && !s.serverSearch) {
    const replaceCloudAll = scope !== "temp" && !cloudFailed && s.account === null;
    const replaceCloudAcc = scope === "cloud" && !cloudFailed && s.account !== null;
    const replaceTempAll = scope !== "cloud" && !tempFailed && !tempAddr;
    const replaceTempOne = scope === "temp" && !tempFailed && Boolean(tempAddr);
    const poolRows = new Map<string, UnifiedMail>();
    for (const old of s.inboxPool) {
      if (old.source === "cloud") {
        if (replaceCloudAll) continue;
        if (replaceCloudAcc && old.accountId === s.account) continue;
      } else {
        if (replaceTempAll) continue;
        if (replaceTempOne && old.tempAddress === tempAddr) continue;
      }
      poolRows.set(keyOf(old), old);
    }
    for (const m of normalizedIncoming) {
      if (m.direction !== "outgoing") poolRows.set(keyOf(m), m);
    }
    s.inboxPool = [...poolRows.values()]
      .sort((a, b) => b.timestampMs - a.timestampMs || b.id - a.id)
      .slice(0, 260);
  } else {
    mergePool(
      "inbox",
      normalizedIncoming.filter((m) => m.direction !== "outgoing"),
    );
  }
  upsertStarredSnapshots(normalizedIncoming);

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
  return { cloudFailed, tempFailed };
}

export async function refresh(append = false, forcedScope?: FetchScope) {
  const ticket = ++generation;
  const scope = forcedScope ?? currentFetchScope(append);
  const tempAddr = scope === "temp" && s.address ? s.address : null;

  // Progressive fast-source rendering: when fetching unified inbox ("all") with BOTH sources connected,
  // fire Cloud and Temp concurrently so whichever source finishes first paints immediately!
  const progressiveSplit =
    scope === "all" &&
    !append &&
    !s.serverSearch &&
    s.kind === 0 &&
    Boolean(s.cfg.cloudMail) &&
    Boolean(s.cfg.tempMail);

  s.loading = true;
  s.loadingCloud = scope !== "temp" && Boolean(s.cfg.cloudMail);
  s.loadingTemp =
    scope !== "cloud" &&
    s.kind === 0 &&
    !append &&
    Boolean(s.cfg.tempMail);

  try {
    if (progressiveSplit) {
      let cloudFailed = false;
      let tempFailed = false;

      const runCloud = async () => {
        try {
          const res = await api.inbox({
            cloudAccountId: null,
            cloudType: 0,
            cloudCursorId: 0,
            searchText: "",
            scope: "cloud",
            tempAddress: null,
          });
          if (ticket !== generation) return;
          const r = applyInboxPayload(res, "cloud", false, null);
          cloudFailed = r.cloudFailed;
          s.initialSyncDone = true;
          if (!cloudFailed) {
            s.usingCache = false;
            s.lastSyncedAt = Date.now();
          }
        } catch (e) {
          if (ticket !== generation) return;
          cloudFailed = true;
          s.errors = [
            ...s.errors.filter((x) => x.source !== "cloud"),
            { source: "cloud", address: null, message: String(e) },
          ];
        } finally {
          if (ticket === generation) s.loadingCloud = false;
        }
      };

      const runTemp = async () => {
        try {
          const res = await api.inbox({
            cloudAccountId: null,
            cloudType: 0,
            cloudCursorId: 0,
            searchText: "",
            scope: "temp",
            tempAddress: null,
          });
          if (ticket !== generation) return;
          const r = applyInboxPayload(res, "temp", false, null);
          tempFailed = r.tempFailed;
          s.initialSyncDone = true;
          if (!tempFailed) {
            s.usingCache = false;
            s.lastSyncedAt = Date.now();
          }
        } catch (e) {
          if (ticket !== generation) return;
          tempFailed = true;
          s.errors = [
            ...s.errors.filter((x) => x.source !== "temp"),
            { source: "temp", address: null, message: String(e) },
          ];
        } finally {
          if (ticket === generation) s.loadingTemp = false;
        }
      };

      await Promise.all([runCloud(), runTemp()]);
      if (ticket !== generation) return;
      s.initialSyncDone = true;
      s.usingCache = cloudFailed && tempFailed && s.mails.length > 0;
      void refreshCacheStats();
      if (s.cfg.cloudMail) void refreshSentHistory();
      return;
    }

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

    const { cloudFailed, tempFailed } = applyInboxPayload(
      res,
      scope,
      append,
      tempAddr,
    );
    const allConnectedFailed =
      (scope === "all" &&
        (!s.cfg.cloudMail || cloudFailed) &&
        (!s.cfg.tempMail || tempFailed)) ||
      (scope === "cloud" && cloudFailed) ||
      (scope === "temp" && tempFailed);

    s.usingCache = allConnectedFailed && s.mails.length > 0;
    if (!allConnectedFailed) s.lastSyncedAt = Date.now();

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
    if (ticket === generation) {
      s.loading = false;
      s.loadingCloud = false;
      s.loadingTemp = false;
    }
  }
}

export function mergeIncomingMails(incoming: UnifiedMail[]) {
  if (!incoming.length) return;
  if (initializing) {
    pendingIncoming.push({ guard: captureSourceGuard(), mails: incoming });
    return;
  }
  if (s.onboarding) return;

  const liveTemp = new Set(
    (s.cfg.tempMail?.mailboxes ?? []).map((b) => b.address),
  );
  const filtered = incoming
    .filter((m) => {
      if (m.source === "temp") {
        if (!s.cfg.tempMail) return false;
        if (m.tempAddress && !liveTemp.has(m.tempAddress)) return false;
      } else if (!s.cfg.cloudMail) {
        return false;
      }
      return true;
    })
    .map((m) => {
      const normalized = withDirection(m, "incoming");
      if (localRead.has(keyOf(normalized))) normalized.unread = false;
      return normalized;
    });
  if (!filtered.length) return;

  // Always update inboxPool & starred snapshots even while viewing Sent or Search
  // so sidebar unread badges and starred items stay accurate in real time.
  mergePool(
    "inbox",
    filtered.filter((m) => m.direction !== "outgoing"),
  );
  upsertStarredSnapshots(filtered);
  s.lastSyncedAt = Date.now();
  void refreshCacheStats();

  if (s.filter === "cloud" && s.kind === 1) return;
  if (s.serverSearch) return;

  const rows = new Map<string, UnifiedMail>();
  for (const m of s.mails) rows.set(keyOf(m), m);
  let added = 0;
  for (const m of filtered) {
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
    rows.set(k, m);
  }
  if (added === 0) return;
  s.mails = [...rows.values()].sort(
    (a, b) => b.timestampMs - a.timestampMs || b.id - a.id,
  );
  s.usingCache = false;
  if (filtered.some((m) => m.source === "cloud")) {
    s.total += filtered.filter((m) => m.source === "cloud").length;
  }
}

// Starred view aggregates from independent starredPool + all loaded pools so switching
// from Temp to Starred NEVER hides starred Primary mails!
const allKnownStarredMails = computed<UnifiedMail[]>(() => {
  if (!s.starredKeys.length) return [];
  const starSet = new Set(s.starredKeys);
  const map = new Map<string, UnifiedMail>();
  for (const src of [s.starredPool, s.inboxPool, s.sentPool, s.mails]) {
    for (const m of src) {
      const k = keyOf(m);
      if (starSet.has(k)) map.set(k, m);
    }
  }
  return [...map.values()].sort(
    (a, b) => b.timestampMs - a.timestampMs || b.id - a.id,
  );
});

export const visible = computed(() => {
  const baseList = s.filter === "starred" ? allKnownStarredMails.value : s.mails;
  const list = baseList.filter((m) => {
    if (s.unreadOnly && !m.unread) return false;
    if (s.filter !== "starred" && s.filter !== "all" && s.filter !== m.source) {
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

export const starredCount = computed(() => allKnownStarredMails.value.length);

export function isStarred(m: UnifiedMail): boolean {
  return s.starredKeys.includes(keyOf(m));
}

export function toggleStar(m: UnifiedMail) {
  const k = keyOf(m);
  const srcOwner = m.source === "cloud" ? cloudOwnerKey() : tempOwnerKey();
  if (!srcOwner) return;
  const bucket = [...(starredStore[srcOwner] ?? [])];
  if (bucket.includes(k)) {
    starredStore[srcOwner] = bucket.filter((x) => x !== k);
    s.starredPool = s.starredPool.filter((x) => keyOf(x) !== k);
    notify("已取消收藏");
  } else {
    starredStore[srcOwner] = [k, ...bucket].slice(0, 500);
    s.starredPool = [m, ...s.starredPool.filter((x) => keyOf(x) !== k)];
    notify("已加入收藏夹");
  }
  saveStarredStore(starredStore);
  syncStarredForOwner();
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

export async function refreshSentHistory(
  force = false,
  throwOnError = false,
): Promise<boolean> {
  if (!isTauri() || !s.cfg.cloudMail) return false;
  const now = Date.now();
  if (!force && now - lastSentFetchAt < 30_000) return true;
  const ticket = ++sentFetchGen;
  const guard = captureSourceGuard();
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
    if (ticket !== sentFetchGen || !isSourceGuardValid(guard, "cloud")) {
      return false;
    }
    const cloudErr = res.errors.find((e) => e.source === "cloud");
    if (cloudErr) {
      lastSentFetchAt = 0;
      if (throwOnError) throw new Error(cloudErr.message);
      return false;
    }
    const sent = res.mails
      .filter((m) => m.source === "cloud")
      .map((m) => withDirection(m, "outgoing"));
    if (sent.length) {
      mergePool("sent", sent);
      const sentMap = new Map(sent.map((m) => [keyOf(m), m]));
      if (s.filter === "cloud" && s.kind === 1) {
        const rows = new Map<string, UnifiedMail>();
        for (const m of s.mails) rows.set(keyOf(m), sentMap.get(keyOf(m)) ?? m);
        for (const m of sent) rows.set(keyOf(m), m);
        s.mails = [...rows.values()].sort(
          (a, b) => b.timestampMs - a.timestampMs || b.id - a.id,
        );
      }
      if (s.activeMail) {
        const fresh = sentMap.get(keyOf(s.activeMail));
        if (fresh) s.activeMail = fresh;
      }
    }
    return true;
  } catch (e) {
    if (ticket === sentFetchGen) lastSentFetchAt = 0;
    if (throwOnError) throw e;
    return false;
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

export function extractAllEmailAddrs(raw: string): string[] {
  if (!raw.trim()) return [];
  const out: string[] = [];
  for (const part of raw.split(/[,;，；\n\r]+/)) {
    const addr = extractEmailAddr(part);
    if (addr && !out.includes(addr)) out.push(addr);
  }
  return out;
}

export interface SentMatchSummary {
  delivered: UnifiedMail[];
  acceptedOrDelayed: UnifiedMail[];
  failed: UnifiedMail[];
}

export function matchSentCandidates(
  sentPool: UnifiedMail[],
  snapshot: ComposeSubmitSnapshot,
): SentMatchSummary {
  const wantedTo = new Set(
    snapshot.to.map((x) => extractEmailAddr(x)).filter(Boolean),
  );
  const wantedSubj = snapshot.subject.trim().toLowerCase();
  const wantedAccEmail = snapshot.accountEmail.trim().toLowerCase();
  const minTs = snapshot.startedAt
    ? snapshot.startedAt - 90_000
    : Date.now() - 5 * 60_000;

  const delivered: UnifiedMail[] = [];
  const acceptedOrDelayed: UnifiedMail[] = [];
  const failed: UnifiedMail[] = [];

  for (const m of sentPool) {
    if (m.source !== "cloud") continue;
    if (m.timestampMs > 0 && m.timestampMs < minTs) continue;
    const sameAcc =
      m.accountId === snapshot.accountId ||
      (wantedAccEmail &&
        extractEmailAddr(m.senderAddress) === wantedAccEmail);
    if (!sameAcc) continue;

    const recAddrs = new Set(extractAllEmailAddrs(m.recipient));
    if (wantedTo.size === 0 || recAddrs.size !== wantedTo.size) continue;
    if (![...wantedTo].every((addr) => recAddrs.has(addr))) continue;

    const mailSubj = (m.subject || "").trim().toLowerCase();
    if (mailSubj !== wantedSubj) continue;

    if (isSendFailed(m)) {
      failed.push(m);
    } else if (m.sendStatus === 2) {
      delivered.push(m);
    } else {
      acceptedOrDelayed.push(m);
    }
  }
  return { delivered, acceptedOrDelayed, failed };
}

/**
 * Detects recipients that are local temp mailboxes sharing the exact same root domain
 * as the Cloud Mail sender (e.g. `me@example.com` -> `abc@example.com`).
 * `cloud-mail` routes same-domain sends internally and rejects addresses not in its own DB.
 * Random subdomains (e.g. `abc@sub.example.com`) have a different domain and pass cleanly.
 */
export function findSameDomainTempConflicts(
  senderEmail: string,
  recipients: string[],
): string[] {
  const senderDom = emailDomain(senderEmail);
  const tempBoxes = s.cfg.tempMail?.mailboxes ?? [];
  if (!senderDom || !tempBoxes.length || !recipients.length) return [];
  const tempSet = new Set(tempBoxes.map((b) => b.address.toLowerCase()));
  const hits: string[] = [];
  for (const raw of recipients) {
    const addr = extractEmailAddr(raw);
    if (!addr || !tempSet.has(addr)) continue;
    if (emailDomain(addr) === senderDom && !hits.includes(addr)) {
      hits.push(addr);
    }
  }
  return hits;
}

export function isOutgoingMail(m: UnifiedMail): boolean {
  if (m.source !== "cloud") return false;
  if (m.direction === "outgoing") return true;
  if (m.direction === "incoming") return false;
  const k = keyOf(m);
  if (s.sentPool.some((x) => keyOf(x) === k)) return true;
  if (s.inboxPool.some((x) => keyOf(x) === k)) return false;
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

/**
 * Returns a CONFIRMED own address belonging to this user's configured mailbox/aliases.
 * Returns `""` when identity is ambiguous or missing so unknown-alias mails NEVER
 * bleed into another alias's conversation thread.
 */
export function ownAddressOf(m: UnifiedMail): string {
  if (m.source === "temp") return (m.tempAddress || "").toLowerCase();
  if (m.accountId !== null) {
    const acc = s.accounts.find((a) => a.accountId === m.accountId);
    if (acc) return acc.email.toLowerCase();
  }
  const ownSet = new Set(s.accounts.map((a) => a.email.toLowerCase()));
  const cand = isOutgoingMail(m)
    ? extractEmailAddr(m.senderAddress)
    : extractEmailAddr(m.recipient);
  if (cand && (ownSet.size === 0 || ownSet.has(cand))) {
    return cand;
  }
  return "";
}

export interface ThreadMessage {
  mail: UnifiedMail;
  direction: "in" | "out";
}

// Strict alias-scoped conversation thread: BOTH sides MUST have a confirmed, identical
// own alias before grouping; mails with unknown identity stay safely isolated.
export const conversationThread = computed<ThreadMessage[]>(() => {
  const cur = selected.value;
  if (!cur) return [];
  const curDir: "in" | "out" = isOutgoingMail(cur) ? "out" : "in";
  if (s.readerMode === "single") {
    return [{ mail: cur, direction: curDir }];
  }
  const peer = peerAddressOf(cur);
  const curOwn = ownAddressOf(cur);
  if (!peer || !curOwn) {
    return [{ mail: cur, direction: curDir }];
  }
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
      if (!mailPeer || mailPeer !== peer) return;
      if (!mailOwn || mailOwn !== curOwn) return;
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
    if (!mail || !mail.unread || isOutgoingMail(mail) || !isTauri()) return;
    const targetKey = keyOf(mail);
    const guard = captureSourceGuard();
    autoReadTimer = setTimeout(() => {
      const cur = selected.value;
      if (
        !cur ||
        keyOf(cur) !== targetKey ||
        !cur.unread ||
        !isSourceGuardValid(guard, cur.source)
      ) {
        return;
      }
      const { owner, epoch } = sourceIdentity(cur.source, guard);
      void api
        .read(cur.source, cur.id, cur.tempAddress, owner, epoch)
        .then(() => {
          if (isSourceGuardValid(guard, cur.source)) {
            setMailReadLocally(targetKey, cur.source);
          }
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
  const seen = new Map<string, UnifiedMail>();

  // Aggregate from the independent inboxPool first so switching to Sent, single account,
  // single temp box, Starred, or Search never wipes sidebar unread badges.
  for (const m of s.inboxPool) {
    if (!isOutgoingMail(m)) seen.set(keyOf(m), m);
  }
  for (const m of s.mails) {
    if (!isOutgoingMail(m)) seen.set(keyOf(m), m);
  }

  for (const m of seen.values()) {
    if (!m.unread) continue;
    if (m.source === "cloud") {
      if (!s.cfg.cloudMail) continue;
      cloud++;
      if (m.accountId !== null) {
        byAccount[m.accountId] = (byAccount[m.accountId] ?? 0) + 1;
      }
    } else {
      if (!s.cfg.tempMail) continue;
      temp++;
      if (m.tempAddress) {
        byTemp[m.tempAddress] = (byTemp[m.tempAddress] ?? 0) + 1;
      }
    }
  }
  return { all: cloud + temp, cloud, temp, byAccount, byTemp };
});

function applyScopeState(
  f: Filter,
  account: number | null = null,
  address = "",
  kind: 0 | 1 = 0,
) {
  s.menu = false;
  s.batchMode = false;
  s.checkedKeys = [];
  s.serverSearch = "";
  searchSeed = [];
  s.filter = f;
  s.account = f === "cloud" && kind === 0 ? account : null;
  s.address = f === "temp" ? address : "";
  s.kind = f === "cloud" ? kind : 0;
}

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
  applyScopeState(f, account, address, kind);

  const remembered = lastSelectedByScope[listScopeKey()] || "";
  const hit = remembered
    ? visible.value.find((x) => keyOf(x) === remembered) ?? null
    : null;
  s.selected = hit ? remembered : "";
  s.activeMail = hit;

  if (!s.onboarding) {
    if (f === "starred") {
      // Starred view renders immediately from allKnownStarredMails across all sources!
      if (!s.inboxPool.length && !s.mails.length) void refresh();
      return;
    }
    if (
      f === "temp" &&
      address &&
      s.mails.some((m) => m.tempAddress === address)
    ) {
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
    if (s.serverSearch && q.trim() !== s.serverSearch) {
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

function nextDraftId(): string {
  return `draft-${Date.now()}-${++draftSeq}`;
}

export function hasComposeContent(draft: ComposeDraft | null): boolean {
  if (!draft) return false;
  return (
    Boolean(draft.dirty) ||
    Boolean(draft.to.trim()) ||
    Boolean(draft.cc.trim()) ||
    Boolean(draft.bcc.trim()) ||
    Boolean(draft.subject.trim()) ||
    Boolean(draft.text.trim()) ||
    (draft.attachments?.length ?? 0) > 0
  );
}

export function isComposeOwnerCurrent(draft: ComposeDraft | null): boolean {
  if (!draft || !s.cfg.cloudMail) return false;
  const curOwner = rawCloudOwner();
  if (!curOwner || draft.ownerKey !== curOwner) return false;
  const curEpoch = s.cfg.cloudEpoch ?? null;
  if (
    draft.cloudEpoch !== null &&
    curEpoch !== null &&
    draft.cloudEpoch !== curEpoch
  ) {
    return false;
  }
  return true;
}

export function touchComposeDraft() {
  if (!s.compose) return;
  s.compose.revision = (s.compose.revision ?? 0) + 1;
  s.compose.dirty = true;
}

export function openCompose(
  preset?: Partial<ComposeDraft>,
  forceReplace = false,
) {
  if (!s.cfg.cloudMail) {
    s.settingsEditTarget = "cloud";
    s.settingsTab = "connections";
    s.settings = true;
    return;
  }
  // Drop stale compose draft if cloud account changed before opening.
  if (s.compose && !isComposeOwnerCurrent(s.compose)) {
    s.compose = null;
    s.composeMinimized = false;
  }
  // If user has a minimized in-session draft and opens fresh compose without preset, resume it!
  if (!preset && s.compose && s.composeMinimized) {
    s.composeMinimized = false;
    return;
  }
  // Protect an existing non-empty draft (e.g. minimized) from silent overwrite on forward/expand.
  if (preset && !forceReplace && s.compose && hasComposeContent(s.compose)) {
    ask(
      "当前已有未发送的邮件草稿，继续将覆盖原草稿。确认覆盖？",
      async () => {
        openCompose(preset, true);
      },
      { confirmLabel: "覆盖并新建" },
    );
    return;
  }
  // For fresh compose, only auto-select when user is scoped to an alias or has a single account;
  // when multiple aliases exist in "all" view, require explicit selection to prevent sending from wrong alias.
  const defaultAccount =
    preset?.accountId !== undefined
      ? preset.accountId
      : s.account !== null
        ? s.account
        : s.accounts.length === 1
          ? s.accounts[0].accountId
          : null;
  s.menu = false;
  s.composeMinimized = false;
  s.compose = {
    draftId: nextDraftId(),
    revision: 0,
    ownerKey: rawCloudOwner() ?? "",
    cloudEpoch: s.cfg.cloudEpoch ?? null,
    accountId: defaultAccount,
    sendType: preset?.sendType ?? "",
    replyEmailId: preset?.replyEmailId ?? null,
    to: preset?.to ?? "",
    cc: preset?.cc ?? "",
    bcc: preset?.bcc ?? "",
    subject: preset?.subject ?? "",
    text: preset?.text ?? "",
    attachments: preset?.attachments ? [...preset.attachments] : [],
    forwardedAttachmentNote: preset?.forwardedAttachmentNote ?? "",
    dirty: false,
    uncertainSend: false,
    lastSubmit: null,
    lastSendError: "",
  };
}

export function minimizeCompose() {
  if (!s.compose) return;
  s.composeMinimized = true;
}

export function restoreCompose() {
  if (!s.compose) return;
  if (!isComposeOwnerCurrent(s.compose)) {
    s.compose = null;
    s.composeMinimized = false;
    notify("主力账号已变更，旧账号草稿已隔离清理", "error");
    return;
  }
  s.composeMinimized = false;
}

export function closeCompose(force = false) {
  if (!s.compose) return;
  if (!force && hasComposeContent(s.compose)) {
    ask("放弃当前正在撰写的邮件草稿？", async () => {
      s.compose = null;
      s.composeMinimized = false;
    });
    return;
  }
  s.compose = null;
  s.composeMinimized = false;
}

export const requestCloseCompose = () => closeCompose(false);

export type SendOutcome =
  | "accepted"
  | "delivered"
  | "delayed"
  | "failed"
  | "uncertain"
  | "error"
  | "stale";

export interface SendResult {
  ok: boolean;
  outcome: SendOutcome;
  uncertain: boolean;
  error?: string;
  mail?: UnifiedMail;
}

export async function sendEmail(args: SendEmailArgs): Promise<SendResult> {
  if (s.sending) return { ok: false, outcome: "error", uncertain: false };
  const guard = captureSourceGuard();
  const { owner, epoch } = sourceIdentity("cloud", guard);
  if (
    (args.expectedOwner && args.expectedOwner !== owner) ||
    (args.expectedEpoch !== undefined &&
      args.expectedEpoch !== null &&
      epoch !== null &&
      args.expectedEpoch !== epoch)
  ) {
    notify("主力邮局账号已变更，已阻止跨账号发信", "error");
    return { ok: false, outcome: "stale", uncertain: false };
  }
  s.sending = true;
  s.uncertainSend = "";
  try {
    const sent = await api.sendCloudEmail({
      ...args,
      expectedOwner: args.expectedOwner ?? owner,
      expectedEpoch: args.expectedEpoch ?? epoch,
    });
    if (!isSourceGuardValid(guard, "cloud")) {
      return { ok: false, outcome: "stale", uncertain: false };
    }
    const acc = s.accounts.find((a) => a.accountId === args.accountId);
    const optimistic: UnifiedMail = {
      ...sent,
      source: "cloud",
      direction: "outgoing",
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
    setTimeout(() => {
      if (isSourceGuardValid(guard, "cloud")) {
        void refreshSentHistory(true);
      }
    }, 1200);

    if (isSendFailed(sent)) {
      const errMsg = `${sendStatusLabel(sent)}：${sent.sendError || "收件人不存在或被邮局退回"}`;
      notify(`${errMsg}（草稿已保留）`, "error");
      return {
        ok: false,
        outcome: "failed",
        uncertain: false,
        error: errMsg,
        mail: optimistic,
      };
    }
    if (sent.sendStatus === 2) {
      notify(args.sendType === "reply" ? "回复已送达" : "邮件已送达");
      return {
        ok: true,
        outcome: "delivered",
        uncertain: false,
        mail: optimistic,
      };
    }
    if (sent.sendStatus === 5) {
      notify("邮局已受理，当前投递延迟，将自动重试");
      return {
        ok: true,
        outcome: "delayed",
        uncertain: false,
        mail: optimistic,
      };
    }
    notify(args.sendType === "reply" ? "邮局已受理回复" : "邮局已受理发信");
    return {
      ok: true,
      outcome: "accepted",
      uncertain: false,
      mail: optimistic,
    };
  } catch (e) {
    if (!isSourceGuardValid(guard, "cloud")) {
      return { ok: false, outcome: "stale", uncertain: false };
    }
    const msg = String(e);
    const uncertain = /超时|timeout|中断|连接失败|network/i.test(msg);
    if (uncertain) {
      s.uncertainSend =
        "发送请求超时或连接中断，邮局可能已受理。已保留草稿，请先查看「已发送」避免重复发信。";
      notify("发送结果待确认，已保留草稿，请先检查「已发送」", "error");
      return { ok: false, outcome: "uncertain", uncertain: true, error: msg };
    }
    notify(msg, "error");
    return { ok: false, outcome: "error", uncertain: false, error: msg };
  } finally {
    s.sending = false;
  }
}

export function ask(
  title: string,
  fn: () => Promise<void>,
  opts?: Partial<
    Pick<ConfirmDialog, "confirmLabel" | "secondaryLabel" | "secondaryAction">
  >,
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

function purgeTempAddressState(address: string) {
  const keepMail = (m: UnifiedMail) =>
    !(m.source === "temp" && m.tempAddress === address);
  searchSeed = searchSeed.filter(keepMail);
  s.mails = s.mails.filter(keepMail);
  s.inboxPool = s.inboxPool.filter(keepMail);
  s.starredPool = s.starredPool.filter(keepMail);
  s.checkedKeys = s.checkedKeys.filter((k) => !isTempAddressKey(k, address));
  s.errors = s.errors.filter(
    (e) => !(e.source === "temp" && e.address === address),
  );
  for (const k of [...localRead]) {
    if (isTempAddressKey(k, address)) localRead.delete(k);
  }
  for (const [scopeKey, selKey] of Object.entries(lastSelectedByScope)) {
    if (scopeKey.endsWith(`|${address}`) || isTempAddressKey(selKey, address)) {
      delete lastSelectedByScope[scopeKey];
    }
  }
  const tKey = tempOwnerKey();
  if (tKey && starredStore[tKey]?.length) {
    const next = starredStore[tKey].filter((k) => !isTempAddressKey(k, address));
    if (next.length !== starredStore[tKey].length) {
      starredStore[tKey] = next;
      saveStarredStore(starredStore);
    }
  }
  syncStarredForOwner();
  if (s.address === address) s.address = "";
  if (
    (s.activeMail?.source === "temp" && s.activeMail.tempAddress === address) ||
    isTempAddressKey(s.selected, address)
  ) {
    selectMail(null);
  }
}

export function destroy(address: string, localOnly = false) {
  const guard = captureSourceGuard();
  const runLocalRemove = async () => {
    if (!isSourceGuardValid(guard, "temp")) {
      notify("临时邮局连接已变更，操作已取消", "error");
      return;
    }
    const { owner, epoch } = sourceIdentity("temp", guard);
    await api.destroy(address, true, owner, epoch);
    if (!isSourceGuardValid(guard, "temp")) return;
    purgeTempAddressState(address);
    await loadConfig();
    await refresh(false, "temp");
    notify("已从本机移除该临时邮箱");
  };

  if (localOnly) {
    ask(
      `仅从本机移除 ${address} 的本地凭证与缓存？（不会调用远端销毁接口）`,
      runLocalRemove,
      { confirmLabel: "仅从本机移除" },
    );
    return;
  }
  ask(`销毁 ${address}？服务器上的邮箱和本地凭证将被移除。`, async () => {
    if (!isSourceGuardValid(guard, "temp")) {
      notify("临时邮局连接已变更，操作已取消", "error");
      return;
    }
    const { owner, epoch } = sourceIdentity("temp", guard);
    try {
      await api.destroy(address, false, owner, epoch);
      if (!isSourceGuardValid(guard, "temp")) return;
      purgeTempAddressState(address);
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
            secondaryAction: runLocalRemove,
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
            secondaryAction: runLocalRemove,
          },
        );
      } else {
        ask(msg, runLocalRemove, { confirmLabel: "仅从本机移除" });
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
    applyScopeState("temp", null, box.address, 0);
    s.search = "";
    s.serverSearch = "";
    searchSeed = [];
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
  const guard = captureSourceGuard();
  const targetKey = keyOf(m);
  return action(async () => {
    if (!isSourceGuardValid(guard, m.source)) {
      throw new Error("邮局连接已变更，请重试");
    }
    const { owner, epoch } = sourceIdentity(m.source, guard);
    await api.read(m.source, m.id, m.tempAddress, owner, epoch);
    if (isSourceGuardValid(guard, m.source)) {
      setMailReadLocally(targetKey, m.source);
    }
  });
}

export function remove(m: UnifiedMail) {
  const guard = captureSourceGuard();
  ask(`删除「${m.subject || "无主题"}」？此操作不可撤销。`, async () => {
    if (!isSourceGuardValid(guard, m.source)) {
      notify("邮局连接已变更，已取消删除", "error");
      return;
    }
    const targetKey = keyOf(m);
    const list = visible.value;
    const idx = list.findIndex((row) => keyOf(row) === targetKey);
    const threadFallback =
      idx === -1
        ? conversationThread.value
            .map((item) => item.mail)
            .find((row) => keyOf(row) !== targetKey) ?? null
        : null;
    const nextRow =
      idx !== -1
        ? list[idx + 1] ?? list[idx - 1] ?? null
        : threadFallback ?? list[0] ?? null;
    const { owner, epoch } = sourceIdentity(m.source, guard);
    await api.delete(m.source, m.id, m.tempAddress, owner, epoch);
    if (!isSourceGuardValid(guard, m.source)) return;
    searchSeed = searchSeed.filter((row) => keyOf(row) !== targetKey);
    s.mails = s.mails.filter((row) => keyOf(row) !== targetKey);
    s.inboxPool = s.inboxPool.filter((row) => keyOf(row) !== targetKey);
    s.sentPool = s.sentPool.filter((row) => keyOf(row) !== targetKey);
    s.starredPool = s.starredPool.filter((row) => keyOf(row) !== targetKey);
    s.checkedKeys = s.checkedKeys.filter((k) => k !== targetKey);
    pruneStarredKeys(new Set([targetKey]));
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
  shouldContinue?: (item: T) => boolean,
) {
  let ok = 0;
  let aborted = false;
  const failedItems: { item: T; reason: string }[] = [];
  for (let i = 0; i < items.length; i += concurrency) {
    const rawChunk = items.slice(i, i + concurrency);
    const chunk = shouldContinue
      ? rawChunk.filter((item) => {
          const valid = shouldContinue(item);
          if (!valid) aborted = true;
          return valid;
        })
      : rawChunk;
    if (!chunk.length) {
      if (aborted) break;
      continue;
    }
    const results = await Promise.allSettled(chunk.map(worker));
    results.forEach((r, idx) => {
      if (r.status === "fulfilled") ok++;
      else failedItems.push({ item: chunk[idx], reason: String(r.reason) });
    });
    if (aborted) break;
  }
  return { ok, failed: failedItems.length, aborted, failedItems };
}

export async function batchMarkRead(targets?: UnifiedMail[]) {
  if (s.batchBusy) return;
  const unread = (targets ?? checkedMails.value).filter((m) => m.unread);
  if (!unread.length) {
    notify("所选邮件均已读");
    return;
  }
  const guard = captureSourceGuard();
  s.batchBusy = true;
  try {
    const { ok, failed, aborted } = await runChunked(
      unread,
      5,
      async (m) => {
        if (!isSourceGuardValid(guard, m.source)) {
          throw new Error("连接已变更");
        }
        const { owner, epoch } = sourceIdentity(m.source, guard);
        await api.read(m.source, m.id, m.tempAddress, owner, epoch);
        if (isSourceGuardValid(guard, m.source)) {
          setMailReadLocally(keyOf(m), m.source);
        }
      },
      (m) => isSourceGuardValid(guard, m.source),
    );
    if (aborted) {
      notify("邮局连接已变更，已中止剩余批量已读操作", "error");
    } else if (failed === 0) {
      notify(`已将 ${ok} 封邮件标为已读`);
    } else {
      notify(`已标已读 ${ok} 封，${failed} 封失败`, "error");
    }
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
  const targets = [...checkedMails.value];
  if (!targets.length || s.batchBusy) return;
  const guard = captureSourceGuard();
  ask(
    `确认批量删除选中的 ${targets.length} 封邮件？此操作不可撤销。`,
    async () => {
      s.batchBusy = true;
      const removed = new Set<string>();
      const validRemoved = new Set<string>();
      try {
        const { ok, failed, aborted } = await runChunked(
          targets,
          5,
          async (m) => {
            if (!isSourceGuardValid(guard, m.source)) {
              throw new Error("连接已变更");
            }
            const { owner, epoch } = sourceIdentity(m.source, guard);
            await api.delete(m.source, m.id, m.tempAddress, owner, epoch);
            removed.add(keyOf(m));
            if (isSourceGuardValid(guard, m.source)) {
              validRemoved.add(keyOf(m));
            }
          },
          (m) => isSourceGuardValid(guard, m.source),
        );
        if (validRemoved.size) {
          searchSeed = searchSeed.filter((r) => !validRemoved.has(keyOf(r)));
          s.mails = s.mails.filter((r) => !validRemoved.has(keyOf(r)));
          s.inboxPool = s.inboxPool.filter((r) => !validRemoved.has(keyOf(r)));
          s.sentPool = s.sentPool.filter((r) => !validRemoved.has(keyOf(r)));
          s.starredPool = s.starredPool.filter(
            (r) => !validRemoved.has(keyOf(r)),
          );
          pruneStarredKeys(validRemoved);
          if (
            validRemoved.has(s.selected) ||
            (s.activeMail && validRemoved.has(keyOf(s.activeMail)))
          ) {
            selectMail(visible.value[0] ?? null);
          }
        }
        exitBatchMode();
        if (aborted) {
          notify(
            `邮局连接已变更，已中止剩余批量删除（此前已删 ${ok} 封）`,
            "error",
          );
        } else if (failed === 0) {
          notify(`已删除 ${ok} 封邮件`);
        } else {
          notify(`已删除 ${ok} 封，${failed} 封失败`, "error");
        }
        if (!aborted && removed.size) void refresh();
      } finally {
        s.batchBusy = false;
      }
    },
  );
}

export function destroyAllTempMailboxes() {
  const boxes = [...(s.cfg.tempMail?.mailboxes ?? [])];
  if (!boxes.length || s.busy) return;
  const guard = captureSourceGuard();
  ask(
    `销毁全部 ${boxes.length} 个本地临时邮箱？仅服务端返回明确销毁确认的地址会移除本地凭证。`,
    async () => {
      s.busy = true;
      const destroyedAddrs: string[] = [];
      try {
        const { ok, failed, aborted, failedItems } = await runChunked(
          boxes,
          4,
          async (b) => {
            if (!isSourceGuardValid(guard, "temp")) {
              throw new Error("连接已变更");
            }
            const { owner, epoch } = sourceIdentity("temp", guard);
            await api.destroy(b.address, false, owner, epoch);
            destroyedAddrs.push(b.address);
          },
          () => isSourceGuardValid(guard, "temp"),
        );
        if (isSourceGuardValid(guard, "temp")) {
          for (const addr of destroyedAddrs) {
            purgeTempAddressState(addr);
          }
          s.address = "";
          await loadConfig();
          await refresh(false, "temp");
        }
        if (aborted) {
          notify("临时邮局连接已变更，已中止剩余销毁操作", "error");
        } else if (failed === 0) {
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
  // Extract FULL sanitized plain text from HTML-only emails instead of truncating to 200-char preview.
  const fullBody =
    m.text.trim() || extractSanitizedPlainText(m.html) || "";
  const header = [
    "",
    "---------- 转发邮件 ----------",
    `发件人: ${sender(m)}${m.senderAddress ? ` <${m.senderAddress}>` : ""}`,
    m.recipient ? `收件人: ${m.recipient}` : "",
    m.date ? `时间: ${m.date}` : "",
    `主题: ${cleanSubj || "无主题"}`,
    "",
    fullBody,
  ]
    .filter((line, i) => i === 0 || i === 6 || line !== "")
    .join("\n");

  const attCount = m.attachments?.length ?? 0;
  const attNames = (m.attachments ?? [])
    .slice(0, 3)
    .map((a) => a.filename || "未命名附件")
    .join("、");
  const forwardedAttachmentNote =
    attCount > 0
      ? `原邮件包含 ${attCount} 个附件（${attNames}${attCount > 3 ? " 等" : ""}）。转发不会自动带入原附件，如需发出请手动添加。`
      : "";

  openCompose({
    accountId: m.source === "cloud" ? m.accountId : null,
    sendType: "",
    replyEmailId: null,
    to: "",
    subject,
    text: header,
    forwardedAttachmentNote,
  });
}
