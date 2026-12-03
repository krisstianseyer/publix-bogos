import { ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import {
  isPermissionGranted,
  requestPermission,
} from "@tauri-apps/plugin-notification";
import { isAndroid } from "./lib/platform";
import type { AdsInfo, Settings, Snapshot, Tab } from "./types";

export const snapshot = ref<Snapshot | null>(null);
export const adsInfo = ref<AdsInfo | null>(null);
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
  await loadAds();
  await listen<Snapshot>("state-updated", (event) => {
    snapshot.value = event.payload;
  });
  booted.value = true;
  if (isAndroid) void askNotificationPermission();
}

/** Android 13+ needs the runtime notification permission before alerts show. */
export async function askNotificationPermission(): Promise<boolean> {
  try {
    if (await isPermissionGranted()) return true;
    return (await requestPermission()) === "granted";
  } catch {
    return false;
  }
}

export async function loadAds() {
  adsInfo.value = await invoke<AdsInfo>("get_ads_info");
}

/** Product images go through the backend, which keeps a copy on disk. */
export function imageSrc(url: string): string {
  const base = snapshot.value?.imageBase;
  if (!base || !url) return url;
  return `${base}/?u=${encodeURIComponent(url)}`;
}

export async function purgeAds() {
  const before = adsInfo.value?.count ?? 0;
  try {
    adsInfo.value = await invoke<AdsInfo>("purge_ads");
    const removed = before - adsInfo.value.count;
    notify(
      removed > 0
        ? `Purged ${removed} old weekly ${removed === 1 ? "ad" : "ads"}.`
        : "Nothing to purge — every saved ad is within the retention rule.",
    );
  } catch (error) {
    notify(String(error));
  }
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
