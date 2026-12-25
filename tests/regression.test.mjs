import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import { beforeEach, describe, it } from "node:test";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";

const require = createRequire(import.meta.url);
const ts = require("typescript");
const vue = require("vue");

const repoRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");

// Minimal in-memory localStorage for deterministic Node tests.
const storage = new Map();
globalThis.localStorage = {
  getItem: (k) => (storage.has(k) ? storage.get(k) : null),
  setItem: (k, v) => {
    storage.set(k, String(v));
  },
  removeItem: (k) => {
    storage.delete(k);
  },
  clear: () => storage.clear(),
};

const OWNER_A = "owner-a@example.org";
const OWNER_B = "owner-b@example.net";
const PEER = "friend@example.com";
const TEMP_ADDR = "code123@temp.example.org";
const TEMP_SAME_DOM = "temp@example.org";

let state = {
  owner: OWNER_A,
  cloudEpoch: 1,
  tempEpoch: 1,
  tempMailboxes: [],
  inboxMails: [],
  sentMails: [],
  inboxQueries: [],
  calls: [],
  cacheWarning: null,
};

const baseApi = {
  config: async () => ({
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
    needsOnboarding: false,
    secretsProtected: true,
    cloudDecryptError: null,
    tempDecryptError: null,
    cloudEpoch: state.cloudEpoch,
    tempEpoch: state.tempEpoch,
    cloudMail: state.owner
      ? {
          url: `https://${state.owner.split("@")[1]}`,
          label: "主力邮局",
          email: state.owner,
        }
      : null,
    tempMail: {
      url: "https://temp.example.org",
      label: "临时邮箱",
      hasSitePassword: false,
      domains: ["temp.example.org", "example.org"],
      defaultDomains: ["temp.example.org"],
      randomSubdomainDomains: ["sub.example.org"],
      enableUserCreateEmail: true,
      enableUserDeleteEmail: true,
      enableMailReadStatus: true,
      enableSendMail: false,
      disableCustomAddressName: false,
      mailboxes: state.tempMailboxes.map((a) => ({
        address: a,
        createdAt: 1,
        sendBalance: 0,
        invalid: false,
      })),
    },
  }),
  syncStatus: async () => ({
    cloudMode: "ws",
    cloudDetail: "",
    cloudLastOkMs: 0,
    cloudWsAliveMs: 0,
    cloudLastError: "",
    cloudNextRetryMs: 0,
    tempMode: "polling",
    tempLastOkMs: 0,
    tempLastError: "",
    tempNextRetryMs: 0,
    shortcutRegistered: true,
    dnd: false,
  }),
  cachedInbox: async () => ({
    schemaVersion: 2,
    updatedAtMs: 0,
    cloudOwner: null,
    tempOwner: null,
    mails: [],
    cloudAccounts: [],
    cacheBytes: 0,
    mailCount: 0,
  }),
  clearCache: async () => {},
  inbox: async (q) => {
    state.inboxQueries.push(q);
    if (q.scope === "temp") {
      return {
        mails: state.inboxMails.filter((m) => m.source === "temp"),
        cloudAccounts: [],
        tempMailboxes: state.tempMailboxes.map((a) => ({
          address: a,
          createdAt: 1,
          sendBalance: 0,
          invalid: false,
        })),
        cloudTotal: 0,
        cloudHasMore: false,
        cloudCursorId: 0,
        errors: [],
        cacheWarning: state.cacheWarning,
      };
    }
    if (q.cloudType === 1) {
      return {
        mails: [...state.sentMails],
        cloudAccounts: state.owner
          ? [{ accountId: 7, email: state.owner, name: "Owner" }]
          : [],
        tempMailboxes: [],
        cloudTotal: state.sentMails.length,
        cloudHasMore: false,
        cloudCursorId: 0,
        errors: [],
        cacheWarning: null,
      };
    }
    return {
      mails:
        q.scope === "cloud"
          ? state.inboxMails.filter((m) => m.source === "cloud")
          : [...state.inboxMails],
      cloudAccounts: state.owner
        ? [{ accountId: 7, email: state.owner, name: "Owner" }]
        : [],
      tempMailboxes: state.tempMailboxes.map((a) => ({
        address: a,
        createdAt: 1,
        sendBalance: 0,
        invalid: false,
      })),
      cloudTotal: state.inboxMails.length,
      cloudHasMore: false,
      cloudCursorId: 0,
      errors: [],
      cacheWarning: state.cacheWarning,
    };
  },
  create: async () => ({
    address: TEMP_ADDR,
    createdAt: Date.now(),
    sendBalance: 0,
    invalid: false,
  }),
  importBox: async () => ({
    address: TEMP_ADDR,
    createdAt: Date.now(),
    sendBalance: 0,
    invalid: false,
  }),
  destroy: async (address, localOnly, expectedOwner, expectedEpoch) => {
    state.calls.push({
      fn: "destroy",
      address,
      localOnly,
      expectedOwner,
      expectedEpoch,
    });
    state.tempMailboxes = state.tempMailboxes.filter((a) => a !== address);
  },
  read: async (source, mailId, tempAddress, expectedOwner, expectedEpoch) => {
    state.calls.push({
      fn: "read",
      owner: state.owner,
      source,
      mailId,
      tempAddress,
      expectedOwner,
      expectedEpoch,
    });
  },
  delete: async (source, mailId, tempAddress, expectedOwner, expectedEpoch) => {
    state.calls.push({
      fn: "delete",
      owner: state.owner,
      source,
      mailId,
      tempAddress,
      expectedOwner,
      expectedEpoch,
    });
  },
  sendCloudEmail: async (args) => {
    state.calls.push({ fn: "sendCloudEmail", owner: state.owner, ...args });
    return makeMail({
      id: 900,
      sender: state.owner,
      senderAddress: state.owner,
      recipient: args.to.join(", "),
      subject: args.subject,
      text: args.text,
      direction: "outgoing",
      sendStatus: 1,
    });
  },
  download: async (key, filename, expectedOwner, expectedEpoch) => {
    state.calls.push({
      fn: "download",
      key,
      filename,
      expectedOwner,
      expectedEpoch,
    });
    return `C:\\Downloads\\${filename}`;
  },
  open: async () => {},
  copy: async () => {},
  copyJwt: async () => {},
  hide: async () => {},
  preferences: async () => {},
  toggleDnd: async (enabled) => enabled,
};

const api = { ...baseApi };

const modules = {
  vue: {
    ...vue,
    onMounted: () => {},
    onBeforeUnmount: () => {},
  },
  "@tauri-apps/api/core": { isTauri: () => true },
  "../safe-mail": { extractSanitizedPlainText: (html) => html.replace(/<[^>]*>/g, " ").trim() },
  "../api/ipc": { api },
  "./MessageBody.vue": {},
  "./EmojiPicker.vue": {},
  "./Icon.vue": {},
  "./SaltSelect.vue": {},
};

function loadModule(relPath, extraExports = "") {
  const full = path.join(repoRoot, "src", relPath);
  let src = fs.readFileSync(full, "utf8");
  if (relPath.endsWith(".vue")) {
    const match = src.match(/<script setup lang="ts">([\s\S]*?)<\/script>/);
    assert.ok(match, `Missing <script setup> in ${relPath}`);
    src = `${match[1]}\nexport { ${extraExports} };`;
  }
  const transpiled = ts.transpileModule(src, {
    compilerOptions: {
      target: ts.ScriptTarget.ES2022,
      module: ts.ModuleKind.CommonJS,
      esModuleInterop: true,
    },
  }).outputText;
  const exportsObj = {};
  const localRequire = (id) => {
    if (id in modules) return modules[id];
    throw new Error(`Unmocked module import "${id}" from ${relPath}`);
  };
  new Function(
    "exports",
    "require",
    "defineEmits",
    "defineExpose",
    "defineProps",
    transpiled,
  )(
    exportsObj,
    localRequire,
    () => () => {},
    () => {},
    () => ({}),
  );
  return exportsObj;
}

const mailFormat = loadModule("mail-format.ts");
modules["../mail-format"] = mailFormat;
const app = loadModule("stores/app.ts");
modules["../stores/app"] = app;

const { s } = app;

const loadReader = () =>
  loadModule(
    "components/MailReaderPane.vue",
    "replyContext, selectBubble, submitQuickReply, quickText, expandToCompose, download",
  );
const loadCompose = () =>
  loadModule(
    "components/ComposeModal.vue",
    "submit, checkSentMailbox, sentCheckHint, sentCheckError, onPickFiles, formError, readingFiles",
  );

function makeMail(overrides = {}) {
  return {
    source: "cloud",
    id: 1,
    accountId: 7,
    tempAddress: null,
    sender: PEER,
    senderAddress: PEER,
    recipient: OWNER_A,
    subject: "Test Subject",
    text: "Hello world",
    html: "",
    date: "2026-12-25T00:00:00Z",
    timestampMs: Date.now(),
    unread: false,
    attachments: [],
    authLink: "",
    code: "",
    sendStatus: null,
    sendError: "",
    direction: "incoming",
    ...overrides,
  };
}

async function resetAll() {
  storage.clear();
  Object.assign(api, baseApi);
  state = {
    owner: OWNER_A,
    cloudEpoch: 1,
    tempEpoch: 1,
    tempMailboxes: [],
    inboxMails: [],
    sentMails: [],
    inboxQueries: [],
    calls: [],
    cacheWarning: null,
  };
  app.resetList();
  s.cfg = await api.config();
  s.onboarding = false;
  s.ready = true;
  s.filter = "all";
  s.accounts = [{ accountId: 7, email: OWNER_A, name: "Owner A" }];
  s.compose = null;
  s.composeMinimized = false;
  s.confirm = null;
  s.starredKeys = [];
  s.starredPool = [];
  s.notice = "";
  s.noticeKind = "info";
}

describe("MuxMail stability & isolation regressions", () => {
  beforeEach(async () => {
    await resetAll();
  });

  it("01. aborts batch delete on account switch and binds expectedOwner/epoch", async () => {
    let releaseFirstBatch;
    const barrier = new Promise((r) => {
      releaseFirstBatch = r;
    });
    s.mails = Array.from({ length: 6 }, (_, i) => makeMail({ id: i + 1 }));
    app.toggleCheckAllVisible();
    api.delete = async (source, id, tempAddr, expectedOwner, expectedEpoch) => {
      state.calls.push({
        owner: state.owner,
        id,
        expectedOwner,
        expectedEpoch,
      });
      await barrier;
    };

    app.batchDelete();
    const job = app.confirmAction();

    state.owner = OWNER_B;
    state.cloudEpoch = 2;
    await app.connectionChanged();
    releaseFirstBatch();
    await job;

    assert.equal(state.calls.length, 5, "6th mail must never dispatch after switch");
    assert.ok(
      state.calls.every(
        (c) =>
          c.owner === OWNER_A &&
          c.expectedOwner === `https://example.org|${OWNER_A}` &&
          c.expectedEpoch === 1,
      ),
    );
  });

  it("01b. aborts batch mark-read on account switch", async () => {
    let releaseFirstBatch;
    const barrier = new Promise((r) => {
      releaseFirstBatch = r;
    });
    s.mails = Array.from({ length: 6 }, (_, i) =>
      makeMail({ id: i + 1, unread: true }),
    );
    app.toggleCheckAllVisible();
    api.read = async (source, id, tempAddr, expectedOwner, expectedEpoch) => {
      state.calls.push({ owner: state.owner, id, expectedOwner, expectedEpoch });
      await barrier;
    };

    const job = app.batchMarkRead();
    state.owner = OWNER_B;
    state.cloudEpoch = 2;
    await app.connectionChanged();
    releaseFirstBatch();
    await job;

    assert.equal(state.calls.length, 5);
    assert.ok(state.calls.every((c) => c.owner === OWNER_A && c.expectedEpoch === 1));
  });

  it("02. isolates full compose draft across Cloud account switches but preserves it when only Temp changes", async () => {
    app.openCompose({
      to: PEER,
      text: "owner A draft",
      sendType: "reply",
      replyEmailId: 1,
    });
    app.minimizeCompose();

    // Only temp epoch changes: cloud draft must remain intact!
    state.tempEpoch = 2;
    await app.connectionChanged();
    assert.ok(s.compose, "temp-only change must not discard cloud compose draft");
    assert.equal(s.compose.text, "owner A draft");

    // Now switch Cloud account (even with same accountId = 7): draft MUST be cleared.
    state.owner = OWNER_B;
    state.cloudEpoch = 2;
    await app.connectionChanged();
    assert.equal(s.compose, null, "cloud switch must clear old account draft");
    app.restoreCompose();
    assert.equal(s.compose, null);
  });

  it("03. clicking incoming bubble inside Sent view replies to peer, never to self", async () => {
    const incoming = makeMail({
      id: 1,
      sender: PEER,
      senderAddress: PEER,
      recipient: OWNER_A,
      direction: "incoming",
    });
    const outgoing = makeMail({
      id: 2,
      sender: OWNER_A,
      senderAddress: OWNER_A,
      recipient: PEER,
      direction: "outgoing",
    });
    s.mails = [outgoing];
    s.inboxPool = [incoming];
    s.sentPool = [outgoing];
    s.filter = "cloud";
    s.kind = 1;
    app.selectMail(outgoing);

    assert.deepEqual(
      app.conversationThread.value.map((x) => x.direction),
      ["in", "out"],
    );

    const reader = loadReader();
    reader.selectBubble(incoming);
    assert.equal(app.isOutgoingMail(incoming), false);
    assert.equal(reader.replyContext.value.to, PEER);

    reader.quickText.value = "Got it!";
    await reader.submitQuickReply();
    const sentCall = state.calls.find((c) => c.fn === "sendCloudEmail");
    assert.deepEqual(sentCall.to, [PEER]);
  });

  it("04. discards stale in-flight send and sent-history results after switching accounts", async () => {
    let finishSend;
    api.sendCloudEmail = () =>
      new Promise((r) => {
        finishSend = r;
      });
    const incoming = makeMail({ id: 10 });
    s.mails = [incoming];
    s.inboxPool = [incoming];
    app.selectMail(incoming);

    const reader = loadReader();
    reader.quickText.value = "late message";
    const sending = reader.submitQuickReply();

    state.owner = OWNER_B;
    state.cloudEpoch = 2;
    await app.connectionChanged();

    finishSend(
      makeMail({
        id: 51,
        sender: OWNER_A,
        senderAddress: OWNER_A,
        recipient: PEER,
        direction: "outgoing",
        sendStatus: 2,
      }),
    );
    await sending;

    assert.equal(s.cfg.cloudMail.email, OWNER_B);
    assert.equal(s.sentPool.length, 0, "Account A sent mail must not leak into Account B");
  });

  it("05. preserves compose draft, attachments, and quick reply draft on explicit send failure (status 3/4/8)", async () => {
    for (const status of [3, 4, 8]) {
      await resetAll();
      app.openCompose({
        to: PEER,
        subject: "Important",
        text: "keep my text",
        attachments: [
          {
            filename: "doc.pdf",
            mimeType: "application/pdf",
            contentBase64: "eA==",
            size: 10,
          },
        ],
      });
      api.sendCloudEmail = async () =>
        makeMail({
          id: 90 + status,
          sender: OWNER_A,
          senderAddress: OWNER_A,
          recipient: PEER,
          direction: "outgoing",
          sendStatus: status,
          sendError: "recipient rejected",
        });

      const comp = loadCompose();
      await comp.submit();
      assert.equal(s.noticeKind, "error");
      assert.ok(s.compose, `status ${status} must retain compose draft`);
      assert.equal(s.compose.text, "keep my text");
      assert.equal(s.compose.attachments.length, 1);
      assert.ok(comp.formError.value.includes("recipient rejected"));
    }

    // Quick reply also retains draft text on status 8.
    await resetAll();
    const incoming = makeMail({ id: 12 });
    s.mails = [incoming];
    s.inboxPool = [incoming];
    app.selectMail(incoming);
    api.sendCloudEmail = async () =>
      makeMail({
        id: 99,
        sender: OWNER_A,
        senderAddress: OWNER_A,
        recipient: PEER,
        direction: "outgoing",
        sendStatus: 8,
        sendError: "bounced",
      });
    const reader = loadReader();
    reader.quickText.value = "do not wipe me";
    await reader.submitQuickReply();
    assert.equal(reader.quickText.value, "do not wipe me");
  });

  it("06. guards minimized draft from silent overwrite and prevents stale send from wiping a newer draft", async () => {
    let finishFirstSend;
    api.sendCloudEmail = () =>
      new Promise((r) => {
        finishFirstSend = r;
      });
    const original = makeMail({ id: 30, subject: "Orig" });
    app.openCompose({ to: PEER, subject: "Draft A", text: "old body" });
    const comp = loadCompose();
    const running = comp.submit();
    app.minimizeCompose();

    // Forwarding while a non-empty minimized draft exists asks for confirmation instead of silently overwriting.
    app.forwardMail(original);
    assert.ok(s.confirm, "must confirm before overwriting non-empty minimized draft");
    assert.equal(s.compose.subject, "Draft A");

    // After user confirms overwrite, a new draft with a new draftId is created.
    await app.confirmAction();
    const draftBId = s.compose.draftId;
    s.compose.text = "brand new draft B";

    // Now Draft A's send resolves — Draft B MUST remain intact!
    finishFirstSend(
      makeMail({
        id: 50,
        sender: OWNER_A,
        senderAddress: OWNER_A,
        recipient: PEER,
        direction: "outgoing",
        sendStatus: 2,
      }),
    );
    await running;

    assert.ok(s.compose, "resolving Draft A must not clear Draft B");
    assert.equal(s.compose.draftId, draftBId);
    assert.equal(s.compose.text, "brand new draft B");
  });

  it("07. blocks slow async FileReader attachment from leaking into a different draft", async () => {
    let mockReader;
    globalThis.FileReader = class {
      readAsDataURL() {
        mockReader = this;
      }
    };
    app.openCompose({ to: PEER, subject: "Draft A", text: "with file" });
    const comp = loadCompose();
    const reading = comp.onPickFiles({
      target: {
        value: "secret.txt",
        files: [{ name: "secret.txt", size: 4, type: "text/plain" }],
      },
    });
    assert.equal(comp.readingFiles.value, 1);

    app.openCompose({ to: "other@example.com", subject: "Draft B", text: "clean" }, true);
    mockReader.result = "data:text/plain;base64,dGVzdA==";
    mockReader.onload();
    await reading;

    assert.equal(comp.readingFiles.value, 0);
    assert.deepEqual(
      s.compose.attachments.map((a) => a.filename),
      [],
      "Draft A attachment must never be added to Draft B",
    );
  });

  it("08. purges starred, pools, and active mail when a temp mailbox is removed locally or destroyed", async () => {
    state.tempMailboxes = [TEMP_ADDR];
    s.cfg = await api.config();
    const tmpMail = makeMail({
      source: "temp",
      id: 8,
      accountId: null,
      tempAddress: TEMP_ADDR,
      recipient: TEMP_ADDR,
      code: "123456",
      unread: true,
    });
    app.mergeIncomingMails([tmpMail]);
    app.toggleStar(tmpMail);
    app.selectMail(tmpMail);

    assert.equal(app.starredCount.value, 1);
    assert.equal(app.unreadCounts.value.temp, 1);

    app.destroy(TEMP_ADDR, true);
    await app.confirmAction();

    app.filter("starred");
    assert.equal(s.cfg.tempMail.mailboxes.length, 0);
    assert.equal(app.starredCount.value, 0);
    assert.equal(app.visible.value.length, 0);
    assert.equal(s.activeMail, null);
    assert.equal(app.unreadCounts.value.temp, 0);
  });

  it("09. matches Sent mailbox strictly by exact recipient set, submit snapshot, and delivery status", async () => {
    const now = Date.now();
    // Substring recipient ("joann@" vs "ann@") must NEVER match; failed status must NEVER say "请勿重复发送".
    state.sentMails = [
      makeMail({
        id: 81,
        sender: OWNER_A,
        senderAddress: OWNER_A,
        recipient: "joann@example.com",
        subject: "Invoice",
        direction: "outgoing",
        sendStatus: 2,
        timestampMs: now,
      }),
      makeMail({
        id: 82,
        sender: OWNER_A,
        senderAddress: OWNER_A,
        recipient: "ann@example.com",
        subject: "Invoice",
        direction: "outgoing",
        sendStatus: 8,
        sendError: "mailbox full",
        timestampMs: now,
      }),
    ];

    app.openCompose({ to: "ann@example.com", subject: "Invoice", text: "hold" });
    s.compose.lastSubmit = {
      accountId: 7,
      accountEmail: OWNER_A,
      to: ["ann@example.com"],
      subject: "Invoice",
      startedAt: now,
    };
    // Even if user edits compose.to after timeout, checkSentMailbox uses lastSubmit!
    s.compose.to = "joann@example.com";

    const comp = loadCompose();
    await comp.checkSentMailbox();

    assert.equal(comp.sentCheckError.value, true);
    assert.ok(comp.sentCheckHint.value.includes("失败/退信"));
    assert.equal(comp.sentCheckHint.value.includes("请勿重复发送"), false);

    // Delivered exact match should report delivered status without conflating accepted/failed.
    const exactMatch = app.matchSentCandidates(
      [
        makeMail({
          id: 83,
          senderAddress: OWNER_A,
          recipient: "ann@example.com, bob@example.com",
          subject: "Team",
          direction: "outgoing",
          sendStatus: 2,
          timestampMs: now,
        }),
      ],
      {
        accountId: 7,
        accountEmail: OWNER_A,
        to: ["bob@example.com", "ann@example.com"],
        subject: "Team",
        startedAt: now,
      },
    );
    assert.equal(exactMatch.delivered.length, 1);
  });

  it("10. creating a temp mailbox from Sent resets kind/account so manual refresh hits temp", async () => {
    s.filter = "cloud";
    s.kind = 1;
    s.account = 7;
    state.tempMailboxes = [TEMP_ADDR];
    await app.makeBox();
    await app.refresh();

    assert.equal(s.filter, "temp");
    assert.equal(s.kind, 0);
    assert.equal(s.account, null);
    assert.equal(s.address, TEMP_ADDR);
    assert.equal(state.inboxQueries.at(-1).scope, "temp");
  });

  it("11. drops incoming temp mails for addresses no longer present in config", async () => {
    state.tempMailboxes = [TEMP_ADDR];
    s.cfg = await api.config();
    const ghost = makeMail({
      source: "temp",
      id: 77,
      accountId: null,
      tempAddress: "deleted@temp.example.org",
      recipient: "deleted@temp.example.org",
      unread: true,
    });
    app.mergeIncomingMails([ghost]);
    assert.equal(s.mails.length, 0);
    assert.equal(s.inboxPool.length, 0);
  });

  it("12. buffers sync:new-mails arriving during init() and merges them after startup refresh", async () => {
    let releaseInbox;
    const gate = new Promise((r) => {
      releaseInbox = r;
    });
    const origInbox = api.inbox;
    api.inbox = async (q) => {
      await gate;
      return origInbox(q);
    };

    const startup = app.init();
    // Wait a microtask until init() is blocked inside refresh().
    await new Promise((r) => setTimeout(r, 10));

    const realtimeMail = makeMail({
      id: 505,
      subject: "Arrived During Init",
      unread: true,
    });
    app.mergeIncomingMails([realtimeMail]);
    assert.equal(s.mails.length, 0, "buffered while init is still running");

    releaseInbox();
    await startup;

    assert.ok(
      s.mails.some((m) => m.id === 505),
      "buffered real-time mail must be merged once init finishes",
    );
  });

  it("13. keeps unreadCounts accurate across view switches and syncs read status across pools", async () => {
    state.tempMailboxes = [TEMP_ADDR];
    s.cfg = await api.config();
    const c1 = makeMail({ id: 1, accountId: 7, unread: true });
    const t1 = makeMail({
      source: "temp",
      id: 2,
      accountId: null,
      tempAddress: TEMP_ADDR,
      recipient: TEMP_ADDR,
      unread: true,
    });
    state.inboxMails = [c1, t1];
    state.sentMails = [
      makeMail({
        id: 3,
        senderAddress: OWNER_A,
        recipient: PEER,
        direction: "outgoing",
        unread: false,
      }),
    ];

    await app.refresh();
    assert.equal(app.unreadCounts.value.all, 2);
    assert.equal(app.unreadCounts.value.cloud, 1);
    assert.equal(app.unreadCounts.value.temp, 1);

    // Switch to Sent view: sidebar unread badges must stay accurate!
    app.filter("cloud", null, "", 1);
    await new Promise((r) => setTimeout(r, 15));
    assert.equal(app.unreadCounts.value.all, 2);
    assert.equal(app.unreadCounts.value.cloud, 1);
    assert.equal(app.unreadCounts.value.temp, 1);

    // Marking c1 read updates unread across all pools and decrements unreadCounts.
    await app.mark(c1);
    assert.equal(app.unreadCounts.value.cloud, 0);
    assert.equal(app.unreadCounts.value.all, 1);
  });

  it("14. surfaces non-blocking cache warnings from inbox responses and clears on dismiss", async () => {
    state.cacheWarning = "无法写入本地缓存文件：disk full";
    await app.refresh();
    assert.equal(s.cacheWarning, "无法写入本地缓存文件：disk full");

    app.dismissCacheWarning();
    assert.equal(s.cacheWarning, "");

    app.handleCacheWarning("background cache write error");
    assert.equal(s.cacheWarning, "background cache write error");
    await app.clearMailCache();
    assert.equal(s.cacheWarning, "");
  });

  it("15. validates pure helpers (code extraction, safe links, same-domain temp warning)", async () => {
    state.tempMailboxes = [TEMP_SAME_DOM, TEMP_ADDR];
    s.cfg = await api.config();

    assert.deepEqual(
      app.findSameDomainTempConflicts(OWNER_A, [TEMP_SAME_DOM, TEMP_ADDR]),
      [TEMP_SAME_DOM],
    );
    assert.equal(
      mailFormat.codeOf(makeMail({ subject: "Your verification code is 849201" })),
      "849201",
    );
    assert.equal(mailFormat.safeLink("javascript:alert(1)"), "");
    assert.equal(
      mailFormat.safeLink("https://example.com/verify?t=1", true),
      "https://example.com/verify?t=1",
    );
  });

  it("16. blocks stale compose submit directly, discards stale sent-history, and handles legacy directionless cache", async () => {
    // 16a: Direct submit on stale ownerKey is refused even if s.compose wasn't cleared yet.
    app.openCompose({ to: PEER, subject: "Stale", text: "nope" });
    s.compose.ownerKey = "https://other.invalid|wrong@other.invalid";
    const comp = loadCompose();
    await comp.submit();
    assert.equal(state.calls.filter((c) => c.fn === "sendCloudEmail").length, 0);
    assert.ok(comp.formError.value.includes("跨账号"));

    // 16b: Stale refreshSentHistory resolving after account switch must not pollute new account.
    await resetAll();
    let resolveSent;
    let interceptedFirstSent = false;
    const origInbox = api.inbox;
    api.inbox = async (q) => {
      if (q.cloudType === 1 && !interceptedFirstSent) {
        interceptedFirstSent = true;
        return new Promise((r) => {
          resolveSent = r;
        });
      }
      return origInbox(q);
    };
    const pendingSent = app.refreshSentHistory(true);
    state.owner = OWNER_B;
    state.cloudEpoch = 2;
    await app.connectionChanged();
    resolveSent({
      mails: [
        makeMail({
          id: 999,
          senderAddress: OWNER_A,
          recipient: PEER,
          direction: "outgoing",
        }),
      ],
      cloudAccounts: [],
      tempMailboxes: [],
      cloudTotal: 1,
      cloudHasMore: false,
      cloudCursorId: 0,
      errors: [],
    });
    await pendingSent;
    assert.equal(s.sentPool.length, 0);

    // 16c: Legacy directionless incoming mail inside Sent view still resolves as incoming.
    await resetAll();
    const legacyIn = makeMail({ id: 41, direction: undefined });
    const legacyOut = makeMail({
      id: 42,
      sender: OWNER_A,
      senderAddress: OWNER_A,
      recipient: PEER,
      direction: undefined,
    });
    s.inboxPool = [legacyIn];
    s.sentPool = [legacyOut];
    s.filter = "cloud";
    s.kind = 1;
    assert.equal(app.isOutgoingMail(legacyIn), false);
    assert.equal(app.isOutgoingMail(legacyOut), true);
  });
});
