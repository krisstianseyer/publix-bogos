import { ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { openUrl } from "@tauri-apps/plugin-opener";
import { check } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";
import { isAndroid } from "./platform";
import type { UpdateInfo } from "../types";

export const updateInfo = ref<UpdateInfo | null>(null);
export const checkingUpdate = ref(false);
export const installingUpdate = ref(false);
export const updateError = ref("");
let lastCheck = 0;

/** Asks GitHub for the newest release. Desktop asks the updater endpoint. */
export async function checkForUpdate(): Promise<UpdateInfo | null> {
  checkingUpdate.value = true;
  updateError.value = "";
  try {
    if (isAndroid) {
      const info = await invoke<UpdateInfo>("check_update");
      updateInfo.value = info.available ? info : null;
      return updateInfo.value;
    }
    const update = await check();
    if (!update) {
      updateInfo.value = null;
      return null;
    }
    updateInfo.value = {
      current: update.currentVersion,
      latest: update.version,
      available: true,
      url: "https://github.com/krisstianseyer/publix-bogos/releases/latest",
      notes: update.body ?? "",
    };
    return updateInfo.value;
  } catch (error) {
    updateError.value = String(error);
    return updateInfo.value;
  } finally {
    checkingUpdate.value = false;
    lastCheck = Date.now();
  }
}

/** Desktop installs in place; Android opens the release page. */
export async function installUpdate() {
  if (!updateInfo.value) return;
  if (isAndroid) {
    await openUrl(updateInfo.value.url);
    return;
  }
  installingUpdate.value = true;
  try {
    const update = await check();
    if (!update) return;
    await update.downloadAndInstall();
    await relaunch();
  } finally {
    installingUpdate.value = false;
  }
}

let timer: ReturnType<typeof setInterval> | undefined;

/** Checks once at launch and then on the interval picked in Settings. */
export function startUpdateChecks(
  enabled: () => boolean,
  intervalHours: () => number,
) {
  if (timer) clearInterval(timer);
  if (!enabled()) return;
  setTimeout(() => {
    if (enabled()) void checkForUpdate();
  }, 4000);
  timer = setInterval(
    () => {
      if (!enabled()) return;
      const hours = Math.max(1, intervalHours() || 24);
      if (Date.now() - lastCheck >= hours * 3_600_000) void checkForUpdate();
    },
    30 * 60_000,
  );
}

export function stopUpdateChecks() {
  if (timer) clearInterval(timer);
  timer = undefined;
}
