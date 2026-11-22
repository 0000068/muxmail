import { Channel, invoke, isTauri } from "@tauri-apps/api/core";
import type { Tab } from "../shared/types";
import "./style.css";

const mail = document.querySelector<HTMLButtonElement>("#mail")!;
const temp = document.querySelector<HTMLButtonElement>("#temp")!;
const status = document.querySelector<HTMLElement>("#status")!;

function reportError(error: unknown) {
  console.error("MuxMail:", error);
  status.textContent = "操作失败";
  status.title = String(error);
  status.hidden = false;
}

function invokeAction(command: string, args?: Record<string, unknown>) {
  status.hidden = true;
  void invoke<void>(command, args).catch(reportError);
}

const switchTab = (tab: Tab) => invokeAction("switch_tab", { tab });
const reload = () => invokeAction("reload_active_tab");
const hide = () => invokeAction("hide_to_tray");
mail.addEventListener("click", () => switchTab("mail"));
temp.addEventListener("click", () => switchTab("temp"));
document.querySelector("#reload")!.addEventListener("click", reload);
document.querySelector("#hide")!.addEventListener("click", hide);

const shortcuts: ReadonlyMap<string, () => void> = new Map([
  ["1", () => switchTab("mail")],
  ["2", () => switchTab("temp")],
  ["r", reload],
]);

function onKeydown(event: KeyboardEvent) {
  if (event.altKey || event.metaKey || event.shiftKey) return;
  const action = event.ctrlKey
    ? shortcuts.get(event.key.toLowerCase())
    : event.key === "Escape" ? hide : undefined;
  if (!action) return;
  event.preventDefault();
  if (!event.repeat) action();
}

// Rust sends the initial selection and subsequent changes, including tray actions.
if (isTauri()) {
  const selection = new Channel<Tab>((tab) => {
    mail.setAttribute("aria-pressed", String(tab === "mail"));
    temp.setAttribute("aria-pressed", String(tab === "temp"));
  });
  invokeAction("connect_sidebar", { selection });
  window.addEventListener("keydown", onKeydown);
} else {
  for (const button of document.querySelectorAll("button")) {
    button.disabled = true;
    button.title += " · 仅桌面端可用";
  }
}
