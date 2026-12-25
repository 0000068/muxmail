import { invoke } from "@tauri-apps/api/core";
import type {
  Account,
  CachedInbox,
  Capabilities,
  Inbox,
  InboxQuery,
  Preferences,
  PublicConfig,
  SendEmailArgs,
  Source,
  SyncStatus,
  TempMailbox,
  UnifiedMail,
  UpdateInfo,
} from "../types/mail";

export const api = {
  config: () => invoke<PublicConfig>("get_config_state"),
  preferences: (p: Preferences) => invoke<void>("save_preferences", { ...p }),
  cloud: (url: string, label: string, email: string, password: string) =>
    invoke<Account[]>("test_and_connect_cloud_mail", {
      url,
      label,
      email,
      password,
    }),
  disconnectCloud: () => invoke<void>("disconnect_cloud_mail"),
  temp: (url: string, label: string, sitePassword: string) =>
    invoke<Capabilities>("test_and_connect_temp_mail", {
      url,
      label,
      sitePassword,
    }),
  disconnectTemp: () => invoke<void>("disconnect_temp_mail"),
  clear: () => invoke<void>("clear_all_local_data"),
  inbox: (q: InboxQuery) => invoke<Inbox>("fetch_unified_inbox", { ...q }),
  cachedInbox: (includeMails = true) =>
    invoke<CachedInbox>("get_cached_inbox", { includeMails }),
  clearCache: () => invoke<void>("clear_mail_cache"),
  checkUpdate: () => invoke<UpdateInfo>("check_for_update"),
  installUpdate: () => invoke<void>("download_and_install_update"),
  create: (enableRandomSubdomain: boolean, name?: string, domain?: string) =>
    invoke<TempMailbox>("create_temp_mailbox", {
      name,
      domain,
      enableRandomSubdomain,
    }),
  importBox: (jwt: string) =>
    invoke<TempMailbox>("import_temp_mailbox", { jwt }),
  destroy: (
    address: string,
    localOnly = false,
    expectedOwner: string | null = null,
    expectedEpoch: number | null = null,
  ) =>
    invoke<void>("delete_temp_mailbox", {
      address,
      localOnly,
      expectedOwner,
      expectedEpoch,
    }),
  copyJwt: (address: string) =>
    invoke<void>("copy_temp_mailbox_jwt", { address }),
  read: (
    source: Source,
    mailId: number,
    tempAddress: string | null,
    expectedOwner: string | null = null,
    expectedEpoch: number | null = null,
  ) =>
    invoke<void>("mark_mail_read", {
      source,
      mailId,
      tempAddress,
      expectedOwner,
      expectedEpoch,
    }),
  delete: (
    source: Source,
    mailId: number,
    tempAddress: string | null,
    expectedOwner: string | null = null,
    expectedEpoch: number | null = null,
  ) =>
    invoke<void>("delete_mail", {
      source,
      mailId,
      tempAddress,
      expectedOwner,
      expectedEpoch,
    }),
  sendCloudEmail: (args: SendEmailArgs) =>
    invoke<UnifiedMail>("send_cloud_email", {
      ...args,
      expectedOwner: args.expectedOwner ?? null,
      expectedEpoch: args.expectedEpoch ?? null,
    }),
  syncStatus: () => invoke<SyncStatus>("get_sync_status"),
  toggleDnd: (enabled: boolean) => invoke<boolean>("toggle_dnd", { enabled }),
  download: (
    key: string,
    filename: string,
    expectedOwner: string | null = null,
    expectedEpoch: number | null = null,
  ) =>
    invoke<string>("download_cloud_attachment", {
      key,
      filename,
      expectedOwner,
      expectedEpoch,
    }),
  open: (url: string) => invoke<void>("open_external_url", { url }),
  copy: (text: string, secret = false) =>
    invoke<void>("copy_text", { text, secret }),
  hide: () => invoke<void>("hide_to_tray"),
};
