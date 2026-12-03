import { ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { Settings, Snapshot, Tab } from "./types";

export const snapshot = ref<Snapshot | null>(null);
export const booted = ref(false);
export const busy = ref(false);
export const tab = ref<Tab>("specials");
export const aboutOpen = ref(false);
export const toast = ref("");
let toastTimer: ReturnType<typeof setTimeout> | undefined;

export function notify(message: string) {
  toast.value = message;
  if (toastTimer) clearTimeout(toastTimer);
  toastTimer = setTimeout(() => {
    toast.value = "";
  }, 4500);
}

export async function init() {
  snapshot.value = await invoke<Snapshot>("get_snapshot");
  await listen<Snapshot>("state-updated", (event) => {
    snapshot.value = event.payload;
  });
  booted.value = true;
}

export async function refresh() {
  if (busy.value) return;
  busy.value = true;
  try {
    snapshot.value = await invoke<Snapshot>("refresh");
    if (snapshot.value?.error) notify(snapshot.value.error);
  } finally {
    busy.value = false;
  }
}

export async function addWatch(name: string) {
  try {
    snapshot.value = await invoke<Snapshot>("add_watch", { name });
    notify(`Now watching “${name}”`);
  } catch (error) {
    notify(String(error));
    throw error;
  }
}

export async function removeWatch(id: string) {
  snapshot.value = await invoke<Snapshot>("remove_watch", { id });
}

let settingsTimer: ReturnType<typeof setTimeout> | undefined;

export function saveSettings(settings: Settings) {
  if (settingsTimer) clearTimeout(settingsTimer);
  settingsTimer = setTimeout(async () => {
    try {
      snapshot.value = await invoke<Snapshot>("save_settings", { settings });
    } catch (error) {
      notify(String(error));
      snapshot.value = await invoke<Snapshot>("get_snapshot");
    }
  }, 120);
}

export async function quit() {
  await invoke("quit_app");
}

export async function testNotification() {
  try {
    await invoke("test_notification");
    notify("Test notification sent.");
  } catch (error) {
    notify(`Notification failed: ${String(error)}`);
  }
}
