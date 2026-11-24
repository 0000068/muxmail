export type Theme = "system" | "light" | "dark";
export type Source = "cloud" | "temp";
export type Filter = Source | "all";
export interface Preferences {
  theme: Theme;
  closeToTray: boolean;
  blockRemoteImages: boolean;
  listPaneWidth: number;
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
  cloudMail: CloudInfo | null;
  tempMail: TempInfo | null;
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
}
export interface InboxQuery {
  cloudAccountId: number | null;
  cloudType: number;
  cloudCursorId: number;
  searchText: string;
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
}
