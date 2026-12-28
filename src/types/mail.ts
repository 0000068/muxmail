export type Theme = "system" | "light" | "dark";
export type Source = "cloud" | "temp";
export type MailDirection = "incoming" | "outgoing";
export type Filter = Source | "all" | "starred";
export type FetchScope = "all" | "cloud" | "temp";

export interface Preferences {
  theme: Theme;
  closeToTray: boolean;
  blockRemoteImages: boolean;
  listPaneWidth: number;
  dnd: boolean;
  globalShortcutEnabled: boolean;
  autostart: boolean;
  tempPollSeconds: number;
  showNotificationDetails: boolean;
  tempSessionOnlyCache: boolean;
}
export interface CloudInfo {
  url: string;
  label: string;
  email: string;
}
export interface Capabilities {
  domains: string[];
  defaultDomains: string[];
  randomSubdomainDomains: string[];
  enableUserCreateEmail: boolean;
  enableUserDeleteEmail: boolean;
  enableMailReadStatus: boolean;
  enableSendMail: boolean;
  disableCustomAddressName: boolean;
}
export interface TempMailbox {
  address: string;
  createdAt: number;
  sendBalance: number;
  invalid: boolean;
}
export interface TempInfo extends Capabilities {
  url: string;
  label: string;
  hasSitePassword: boolean;
  mailboxes: TempMailbox[];
}
export interface PublicConfig extends Preferences {
  configPath: string;
  needsOnboarding: boolean;
  secretsProtected: boolean;
  cloudDecryptError: string | null;
  tempDecryptError: string | null;
  startupError?: string | null;
  cloudMail: CloudInfo | null;
  tempMail: TempInfo | null;
  cloudEpoch?: number;
  tempEpoch?: number;
}
export interface Account {
  accountId: number;
  email: string;
  name: string | null;
}
export interface Attachment {
  filename: string;
  key: string | null;
  size: number;
  mimeType: string;
}
export interface UnifiedMail {
  source: Source;
  id: number;
  accountId: number | null;
  tempAddress: string | null;
  sender: string;
  senderAddress: string;
  recipient: string;
  subject: string;
  text: string;
  html: string;
  unread: boolean;
  code: string;
  authLink: string;
  date: string;
  timestampMs: number;
  attachments: Attachment[];
  sendStatus?: number | null;
  sendError?: string;
  direction?: MailDirection;
}
export interface InboxQuery {
  cloudAccountId: number | null;
  cloudType: number;
  cloudCursorId: number;
  searchText: string;
  scope: FetchScope | null;
  tempAddress: string | null;
}
export interface ServiceError {
  source: Source;
  address: string | null;
  message: string;
}
export interface Inbox {
  mails: UnifiedMail[];
  cloudAccounts: Account[];
  tempMailboxes: TempMailbox[];
  cloudTotal: number;
  cloudHasMore: boolean;
  cloudCursorId: number;
  errors: ServiceError[];
  cacheWarning?: string | null;
}
export interface SendAttachment {
  filename: string;
  mimeType: string;
  contentBase64: string;
}
export interface SendEmailArgs {
  accountId: number;
  name: string;
  sendType: "" | "reply";
  replyEmailId: number | null;
  to: string[];
  cc: string[];
  bcc: string[];
  subject: string;
  text: string;
  attachments: SendAttachment[];
  expectedOwner?: string | null;
  expectedEpoch?: number | null;
}
export interface SyncStatus {
  cloudMode: "idle" | "connecting" | "ws" | "poll" | "auth_expired" | string;
  cloudDetail: string;
  cloudLastOkMs: number;
  cloudWsAliveMs: number;
  cloudLastError: string;
  cloudNextRetryMs: number;
  tempMode: "idle" | "polling" | "disabled" | "auth_expired" | string;
  tempLastOkMs: number;
  tempLastError: string;
  tempNextRetryMs: number;
  shortcutRegistered: boolean;
  dnd: boolean;
}
export interface SyncNewMailsEvent {
  source: Source;
  mails: UnifiedMail[];
}
export interface ComposeAttachmentDraft extends SendAttachment {
  size: number;
}
export interface ComposeSubmitSnapshot {
  accountId: number;
  accountEmail: string;
  to: string[];
  subject: string;
  startedAt: number;
}
export interface ComposeDraft {
  draftId: string;
  revision: number;
  ownerKey: string;
  cloudEpoch: number | null;
  accountId: number | null;
  sendType: "" | "reply";
  replyEmailId: number | null;
  to: string;
  cc: string;
  bcc: string;
  subject: string;
  text: string;
  attachments?: ComposeAttachmentDraft[];
  forwardedAttachmentNote?: string;
  dirty?: boolean;
  uncertainSend?: boolean;
  lastSubmit?: ComposeSubmitSnapshot | null;
  lastSendError?: string;
}
export interface CachedInbox {
  schemaVersion: number;
  updatedAtMs: number;
  cloudOwner: string | null;
  tempOwner: string | null;
  mails: UnifiedMail[];
  cloudAccounts: Account[];
  cacheBytes: number;
  mailCount: number;
}
export interface UpdateInfo {
  currentVersion: string;
  latestVersion: string;
  hasUpdate: boolean;
  releaseName: string;
  notes: string;
  publishedAt: string;
  releaseUrl: string;
  installerName: string | null;
  installerSize: number;
  verifiedDownloadReady: boolean;
  publisherKeyEmbedded: boolean;
  signatureVerified: boolean;
}
export interface UpdateProgress {
  stage: "downloading" | "verifying" | "launching" | "done" | "error" | string;
  downloaded: number;
  total: number;
  message: string;
}
export type GuideTab = "start" | "cloud" | "temp";
