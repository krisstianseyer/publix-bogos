import { ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  isPermissionGranted,
  requestPermission,
} from "@tauri-apps/plugin-notification";
import { isAndroid } from "./lib/platform";
import { productKey } from "./lib/tokens";
import type {
  AdsInfo,
  BogoItem,
  ProductHistory,
  Settings,
  Snapshot,
  StoreResult,
  Tab,
} from "./types";

export const snapshot = ref<Snapshot | null>(null);
export const adsInfo = ref<AdsInfo | null>(null);
export const history = ref<ProductHistory[] | null>(null);
/** The product whose history page is open, if any. */
export const detail = ref<ProductHistory | null>(null);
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
  watchFocus();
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

let lastReload = 0;

/**
 * The phone and the desktop share a database, so re-read it whenever this
 * window comes back to the foreground.
 */
async function reloadFromDatabase() {
  if (!booted.value || Date.now() - lastReload < 4000) return;
  lastReload = Date.now();
  try {
    snapshot.value = await invoke<Snapshot>("reload_state");
  } catch {
    // Offline or the database is unreachable; keep showing what we have.
  }
}

function watchFocus() {
  window.addEventListener("focus", () => void reloadFromDatabase());
  document.addEventListener("visibilitychange", () => {
    if (!document.hidden) void reloadFromDatabase();
  });
  // The native window event also fires when the desktop app returns to front.
  getCurrentWindow()
    .onFocusChanged(({ payload }) => {
      if (payload) void reloadFromDatabase();
    })
    .catch(() => undefined);
}

export async function loadAds() {
  adsInfo.value = await invoke<AdsInfo>("get_ads_info");
}

/** Every product in the saved ad archive, newest week first. */
export async function loadHistory() {
  try {
    history.value = await invoke<ProductHistory[]>("get_history");
  } catch {
    history.value = history.value ?? [];
  }
}

/** Switch tabs and leave any open product page behind. */
export function goTab(next: Tab) {
  detail.value = null;
  tab.value = next;
}

export function closeDetail() {
  detail.value = null;
}

/** Open the history page for an archived product. */
export function openProduct(product: ProductHistory) {
  detail.value = product;
}

/**
 * Open the history page for an ad card. The archive entry is looked up by the
 * same word rules the backend uses; if the ad has not been archived yet the
 * card's own week stands in.
 */
export async function openItemHistory(item: BogoItem) {
  await loadHistory();
  const key = productKey(item.title);
  const archived = (history.value ?? []).find((product) => product.key === key);
  if (archived) {
    detail.value = archived;
    return;
  }
  const week = {
    label: snapshot.value?.ad?.label ?? "This week",
    endDate: item.endDate,
    deal: item.deal,
    saving: item.additionalInfo,
    bogo: item.bogo,
  };
  detail.value = {
    key,
    title: item.title,
    brand: item.brand,
    department: item.department,
    imageUrl: item.imageUrl,
    weeksSeen: 1,
    inCurrent: true,
    currentDeal: item.deal,
    currentSaving: item.additionalInfo,
    bestSaving: item.additionalInfo || null,
    weeks: [week],
  };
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

export async function addWatch(
  name: string,
  kind: "product" | "keywords" = "keywords",
) {
  try {
    snapshot.value = await invoke<Snapshot>("add_watch", { name, kind });
    notify(`Now watching “${name}”`);
  } catch (error) {
    notify(String(error));
    throw error;
  }
}

export async function removeWatch(id: string) {
  snapshot.value = await invoke<Snapshot>("remove_watch", { id });
}

export async function connectDatabase(url: string, token: string) {
  snapshot.value = await invoke<Snapshot>("connect_database", { url, token });
  notify(
    snapshot.value?.db.mode === "turso"
      ? "Connected. Both devices now share this database."
      : "Using the local database.",
  );
}

export async function disconnectDatabase() {
  snapshot.value = await invoke<Snapshot>("disconnect_database");
  notify("Back to the local database on this device.");
}

export async function testDatabase(url: string, token: string) {
  await invoke("test_database", { url, token });
}

export async function searchStores(query: string): Promise<StoreResult[]> {
  return invoke<StoreResult[]>("search_stores", { query });
}

export async function nearbyStores(
  latitude: number,
  longitude: number,
): Promise<StoreResult[]> {
  return invoke<StoreResult[]>("nearby_stores", { latitude, longitude });
}

/** Desktop has no GPS, so the backend guesses from the public IP. */
export async function approximateStores(): Promise<StoreResult[]> {
  return invoke<StoreResult[]>("approx_location");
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
