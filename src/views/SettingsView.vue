<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import {
  Archive,
  Bell,
  Database,
  Download,
  Info,
  LayoutGrid,
  MapPin,
  Palette,
  RefreshCw,
  RotateCcw,
  Store,
  Power,
  Trash2,
} from "@lucide/vue";
import Toggle from "../components/Toggle.vue";
import AccountPanel from "../components/AccountPanel.vue";
import StorePicker from "../components/StorePicker.vue";
import { isAndroid, isPhone } from "../lib/platform";
import {
  checkingUpdate,
  checkForUpdate,
  installUpdate,
  installingUpdate,
  updateError,
  updateInfo,
} from "../lib/updates";
import {
  adsInfo,
  aboutOpen,
  askNotificationPermission,
  busy,
  loadAds,
  notify,
  purgeAds,
  quit,
  refresh,
  retailerName,
  saveSettings,
  snapshot,
  testNotification,
} from "../store";
import type {
  AdDisplay,
  PurgeMode,
  RetailerConfig,
  RetailerInfo,
  Settings,
  StoreResult,
  ThemeMode,
} from "../types";

const settings = computed(() => snapshot.value?.settings);
const storeNumber = ref(settings.value?.storeNumber ?? "");
const postalCode = ref(settings.value?.postalCode ?? "");
const scavioKey = ref(settings.value?.scavioApiKey ?? "");

onMounted(loadAds);
watch(() => snapshot.value?.lastChecked, loadAds);

watch(
  () => snapshot.value?.settings.scavioApiKey,
  (value) => {
    if (value !== undefined) scavioKey.value = value;
  },
);

function commitScavioKey() {
  const value = scavioKey.value.trim();
  if (value === (settings.value?.scavioApiKey ?? "")) return;
  update({ scavioApiKey: value });
  notify(
    value
      ? "Ads will be pulled through Scavio."
      : "Ads will be pulled from Publix directly.",
  );
}

async function testNotificationNow() {
  if (isAndroid && !(await askNotificationPermission())) {
    notify("Allow notifications for Publix BOGOs in Android settings.");
    return;
  }
  await testNotification();
}

watch(
  () => snapshot.value?.settings.storeNumber,
  (value) => {
    if (value !== undefined) storeNumber.value = value;
  },
);

watch(
  () => snapshot.value?.settings.postalCode,
  (value) => {
    if (value !== undefined) postalCode.value = value;
  },
);

function update(patch: Partial<Settings>) {
  if (!snapshot.value) return;
  const next = { ...snapshot.value.settings, ...patch };
  snapshot.value = { ...snapshot.value, settings: next };
  saveSettings(next);
}

function updateNumber(field: "purgeKeepAds" | "purgeAfterDays", event: Event) {
  const value = Number((event.target as HTMLInputElement).value);
  if (!Number.isFinite(value) || value < 1) return;
  update(
    field === "purgeKeepAds"
      ? { purgeKeepAds: value }
      : { purgeAfterDays: value },
  );
}

function formatBytes(bytes: number) {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

function savedLabel(value: string) {
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) return "—";
  return date.toLocaleDateString(undefined, {
    month: "short",
    day: "numeric",
    year: "numeric",
  });
}

function commitStore() {
  const value = storeNumber.value.trim();
  if (!value) {
    storeNumber.value = settings.value?.storeNumber ?? "";
    return;
  }
  if (value === settings.value?.storeNumber) return;
  if (!/^\d{2,5}$/.test(value)) {
    notify("Store number must be 2–5 digits.");
    storeNumber.value = settings.value?.storeNumber ?? "";
    return;
  }
  update({ storeNumber: value });
  notify(`Pulling the ad for store ${value}…`);
}

function commitPostalCode() {
  const value = postalCode.value.trim();
  if (value === (settings.value?.postalCode ?? "")) return;
  update({ postalCode: value });
}

/** Every retailer but Publix, which keeps its own store picker above. */
const otherRetailers = computed(() =>
  (snapshot.value?.retailers ?? []).filter(
    (retailer) => retailer.kind !== "publix",
  ),
);

/** Replace one saved retailer entry, creating it when it is missing. */
function withRetailer(
  retailer: RetailerInfo,
  patch: Partial<RetailerConfig>,
): RetailerConfig[] {
  const current = settings.value?.retailers ?? [];
  const existing = current.find((entry) => entry.id === retailer.id);
  if (existing) {
    return current.map((entry) =>
      entry.id === retailer.id ? { ...entry, ...patch } : entry,
    );
  }
  return [
    ...current,
    {
      id: retailer.id,
      enabled: false,
      storeId: "",
      storeLabel: "",
      ...patch,
    },
  ];
}

function setRetailerEnabled(retailer: RetailerInfo, enabled: boolean) {
  update({ retailers: withRetailer(retailer, { enabled }) });
  notify(
    enabled
      ? `${retailer.name} offers are on.`
      : `${retailer.name} offers are off.`,
  );
}

function commitRetailerStore(retailer: RetailerInfo, event: Event) {
  const value = (event.target as HTMLInputElement).value.trim();
  const current = settings.value?.retailers.find(
    (entry) => entry.id === retailer.id,
  );
  if (value === (current?.storeId ?? "") || value === retailer.storeId) return;
  update({ retailers: withRetailer(retailer, { storeId: value }) });
}

function storePlaceholder(hint: RetailerInfo["storeHint"]): string {
  return hint === "required"
    ? "Store number (required)"
    : "Store number (optional)";
}

const themes: { id: ThemeMode; label: string }[] = [
  { id: "system", label: "System" },
  { id: "light", label: "Light" },
  { id: "dark", label: "Dark" },
];

const displays: { id: AdDisplay; label: string }[] = [
  { id: "cards", label: "Cards" },
  { id: "table", label: "Table" },
  { id: "list", label: "List" },
];

const columnOptions: (2 | 3)[] = [2, 3];

const accents = [
  "auto",
  "#0f766e",
  "#2563eb",
  "#7c3aed",
  "#db2777",
  "#ea580c",
  "#16a34a",
  "#111827",
];

const fonts = [
  "Verdana",
  "Segoe UI",
  "Inter",
  "Georgia",
  "Tahoma",
  "Consolas",
];

const intervals = [1, 3, 6, 12, 24];
const updateIntervals = [6, 12, 24, 48, 168];

const storePicker = ref(false);

function pickStore(store: StoreResult) {
  storePicker.value = false;
  update({ storeNumber: store.storeNumber });
  notify(`Using ${store.name} (#${store.storeNumber}). Refreshing the ad…`);
}
</script>

<template>
  <div class="max-w-3xl px-4 py-5 sm:px-8 sm:py-7">
    <p class="muted text-[11px] font-medium uppercase tracking-wider">
      Preferences
    </p>
    <h1
      class="mt-1 text-[22px] font-semibold leading-tight tracking-tight sm:text-[28px]"
    >
      Settings
    </h1>

    <div v-if="settings" class="mt-6 flex flex-col gap-6">
      <!-- General -->
      <section class="card p-4 sm:p-5">
        <div class="flex items-center gap-2">
          <Store :size="17" :stroke-width="1.7" />
          <h2 class="text-[15px] font-semibold">Ad &amp; checks</h2>
        </div>

        <div class="mt-4 grid gap-4 sm:grid-cols-2">
          <div class="flex flex-col gap-1.5">
            <label class="text-xs font-medium" for="store-number"
              >Publix store number</label
            >
            <input
              id="store-number"
              v-model="storeNumber"
              class="input h-9"
              inputmode="numeric"
              maxlength="5"
              @blur="commitStore"
              @keydown.enter="commitStore"
            />
            <span class="muted text-[11px]"
              >Weekly ads vary by store. Default is 1009.</span
            >
            <button
              type="button"
              class="btn btn-outline mt-0.5 h-8 self-start px-2.5 text-[11px]"
              @click="storePicker = true"
            >
              <MapPin :size="13" />
              Find my store
            </button>
          </div>

          <label class="flex flex-col gap-1.5">
            <span class="text-xs font-medium">Check for ad updates</span>
            <select
              class="input h-9"
              :value="settings.checkIntervalHours"
              @change="
                update({
                  checkIntervalHours: Number(
                    ($event.target as HTMLSelectElement).value,
                  ),
                })
              "
            >
              <option v-for="hours in intervals" :key="hours" :value="hours">
                Every {{ hours }} {{ hours === 1 ? "hour" : "hours" }}
              </option>
            </select>
            <span class="muted text-[11px]"
              >{{
                isAndroid
                  ? "Android also checks in the background on this interval."
                  : "Checks run at the store's ad start; this interval paces retries."
              }}</span
            >
          </label>
        </div>

        <div class="mt-4 flex flex-col gap-1.5">
          <label class="text-xs font-medium" for="scavio-key"
            >Scavio API key <span class="muted">(optional)</span></label
          >
          <input
            id="scavio-key"
            v-model="scavioKey"
            class="input h-9"
            type="password"
            autocomplete="off"
            spellcheck="false"
            placeholder="sk_live_…"
            @blur="commitScavioKey"
            @keydown.enter="commitScavioKey"
          />
          <span class="muted text-[11px]"
            >With a key, the weekly ad is read through Scavio (1 credit per
            store per check). Leave it empty to read Publix directly.</span
          >
        </div>

        <div class="mt-4 flex flex-col gap-3">
          <label class="flex items-center justify-between gap-4">
            <span class="text-sm">Check automatically</span>
            <Toggle
              :model-value="settings.autoCheck"
              label="Check automatically"
              @update:model-value="update({ autoCheck: $event })"
            />
          </label>
          <label class="flex items-center justify-between gap-4">
            <span class="text-sm">{{
              isAndroid
                ? "Notifications for new matches"
                : "Windows notifications for new matches"
            }}</span>
            <Toggle
              :model-value="settings.notificationsEnabled"
              label="Notifications"
              @update:model-value="update({ notificationsEnabled: $event })"
            />
          </label>
          <div class="flex justify-end">
            <button
              class="btn btn-outline h-8 px-2.5 text-[11px]"
              @click="testNotificationNow"
            >
              Send test notification
            </button>
          </div>
          <label
            v-if="!isAndroid"
            class="flex items-center justify-between gap-4"
          >
            <span class="text-sm">Closing the window keeps checking in tray</span>
            <Toggle
              :model-value="settings.closeToTray"
              label="Close to tray"
              @update:model-value="update({ closeToTray: $event })"
            />
          </label>
        </div>

        <div class="mt-4 flex items-center gap-2">
          <button
            class="btn btn-outline h-9 px-3 text-xs"
            :disabled="busy || snapshot?.refreshing"
            @click="refresh"
          >
            <RefreshCw
              :size="14"
              :class="{ 'animate-spin': busy || snapshot?.refreshing }"
            />
            Refresh now
          </button>
          <span class="muted text-xs"
            >Last checked {{ snapshot?.lastCheckedLabel }}</span
          >
        </div>
      </section>

      <!-- Stores & retailers -->
      <section class="card p-4 sm:p-5">
        <div class="flex items-center gap-2">
          <Store :size="17" :stroke-width="1.7" />
          <h2 class="text-[15px] font-semibold">Stores &amp; retailers</h2>
        </div>

        <div class="mt-4 flex flex-col gap-1.5">
          <label class="text-xs font-medium" for="postal-code">ZIP code</label>
          <input
            id="postal-code"
            v-model="postalCode"
            class="input h-9 sm:max-w-xs"
            maxlength="10"
            @blur="commitPostalCode"
            @keydown.enter="commitPostalCode"
          />
          <span class="muted text-[11px]"
            >Used for the retailers that price offers by store</span
          >
        </div>

        <div class="mt-4 flex flex-col gap-4">
          <div
            v-for="retailer in otherRetailers"
            :key="retailer.id"
            class="flex flex-col gap-1.5 border-t border-[var(--border)] pt-4 first:border-t-0 first:pt-0"
          >
            <label class="flex items-start justify-between gap-4">
              <span class="min-w-0">
                <span class="block text-sm">{{ retailer.name }}</span>
                <span class="muted block text-[11px]">{{ retailer.note }}</span>
              </span>
              <Toggle
                :model-value="retailer.enabled"
                :label="retailer.name"
                @update:model-value="setRetailerEnabled(retailer, $event)"
              />
            </label>
            <input
              v-if="retailer.storeHint !== 'none'"
              class="input h-9"
              :value="retailer.storeId"
              :placeholder="storePlaceholder(retailer.storeHint)"
              :aria-label="`${retailer.name} store`"
              @blur="commitRetailerStore(retailer, $event)"
              @keydown.enter="commitRetailerStore(retailer, $event)"
            />
          </div>
        </div>

        <p v-if="!settings.scavioApiKey" class="muted mt-4 text-[11px]">
          Every retailer besides Publix needs a Scavio API key — add one under
          Ad &amp; checks above.
        </p>
      </section>

      <!-- Weekly ad layout -->
      <section class="card p-4 sm:p-5">
        <div class="flex items-center gap-2">
          <LayoutGrid :size="17" :stroke-width="1.7" />
          <h2 class="text-[15px] font-semibold">Weekly ad layout</h2>
        </div>

        <div class="mt-4 flex flex-col gap-4">
          <div>
            <p class="text-xs font-medium">Display type</p>
            <div class="mt-1.5 inline-flex rounded-lg border border-[var(--border)] p-0.5">
              <button
                v-for="option in displays"
                :key="option.id"
                class="rounded-md px-3 py-1.5 text-xs transition-colors"
                :class="
                  settings.adDisplay === option.id
                    ? 'font-semibold'
                    : 'muted hover:text-[var(--text)]'
                "
                :style="
                  settings.adDisplay === option.id
                    ? { background: 'var(--hover)' }
                    : undefined
                "
                @click="update({ adDisplay: option.id })"
              >
                {{ option.label }}
              </button>
            </div>
            <p class="muted mt-1 text-[11px]">
              How ad products are laid out on the Weekly Ad page.
            </p>
          </div>

          <div>
            <p class="text-xs font-medium">Card columns</p>
            <div class="mt-1.5 inline-flex rounded-lg border border-[var(--border)] p-0.5">
              <button
                v-for="count in columnOptions"
                :key="count"
                class="rounded-md px-3 py-1.5 text-xs transition-colors"
                :class="
                  (settings.adColumns ?? 2) === count
                    ? 'font-semibold'
                    : 'muted hover:text-[var(--text)]'
                "
                :style="
                  (settings.adColumns ?? 2) === count
                    ? { background: 'var(--hover)' }
                    : undefined
                "
                @click="update({ adColumns: count })"
              >
                {{ count }} columns
              </button>
            </div>
            <p class="muted mt-1 text-[11px]">
              Card layouts add more columns as the window widens.
            </p>
          </div>
        </div>
      </section>

      <!-- Appearance -->
      <section class="card p-4 sm:p-5">
        <div class="flex items-center gap-2">
          <Palette :size="17" :stroke-width="1.7" />
          <h2 class="text-[15px] font-semibold">Appearance</h2>
        </div>

        <div class="mt-4 flex flex-col gap-4">
          <div>
            <p class="text-xs font-medium">Theme</p>
            <div class="mt-1.5 inline-flex rounded-lg border border-[var(--border)] p-0.5">
              <button
                v-for="theme in themes"
                :key="theme.id"
                class="rounded-md px-3 py-1.5 text-xs transition-colors"
                :class="
                  settings.theme === theme.id
                    ? 'font-semibold'
                    : 'muted hover:text-[var(--text)]'
                "
                :style="
                  settings.theme === theme.id
                    ? { background: 'var(--hover)' }
                    : undefined
                "
                @click="update({ theme: theme.id })"
              >
                {{ theme.label }}
              </button>
            </div>
          </div>

          <div>
            <p class="text-xs font-medium">Accent color</p>
            <div class="mt-1.5 flex flex-wrap items-center gap-2">
              <button
                v-for="color in accents"
                :key="color"
                class="grid h-7 w-7 place-items-center rounded-full border text-[10px] font-semibold"
                :class="
                  settings.accent === color
                    ? 'ring-2 ring-offset-2 ring-offset-[var(--panel)]'
                    : ''
                "
                :style="{
                  background: color === 'auto' ? 'var(--text)' : color,
                  borderColor: 'var(--border)',
                  color: color === 'auto' ? 'var(--panel)' : '#fff',
                  '--tw-ring-color': 'var(--accent)',
                }"
                :title="color === 'auto' ? 'Neutral (auto)' : color"
                @click="update({ accent: color })"
              >
                A
              </button>
              <label
                class="relative grid h-7 w-7 cursor-pointer place-items-center overflow-hidden rounded-full border border-[var(--border)]"
                title="Custom accent color"
              >
                <span class="text-[10px]">+</span>
                <input
                  type="color"
                  class="absolute inset-0 cursor-pointer opacity-0"
                  :value="settings.accent === 'auto' ? '#10b981' : settings.accent"
                  @input="
                    update({
                      accent: ($event.target as HTMLInputElement).value,
                    })
                  "
                />
              </label>
            </div>
          </div>

          <div class="grid gap-4 sm:grid-cols-2">
            <label class="flex flex-col gap-1.5">
              <span class="text-xs font-medium">Font family</span>
              <select
                class="input h-9"
                :value="settings.fontFamily"
                @change="
                  update({
                    fontFamily: ($event.target as HTMLSelectElement).value,
                  })
                "
              >
                <option v-for="font in fonts" :key="font" :value="font">
                  {{ font }}
                </option>
              </select>
            </label>

            <label class="flex flex-col gap-1.5">
              <span class="text-xs font-medium"
                >Font size · {{ settings.fontSize }}px</span
              >
              <input
                type="range"
                min="11"
                max="20"
                step="1"
                class="h-9 w-full"
                :value="settings.fontSize"
                :style="{ accentColor: 'var(--accent)' }"
                @input="
                  update({
                    fontSize: Number(($event.target as HTMLInputElement).value),
                  })
                "
              />
            </label>
          </div>

          <div class="flex items-end gap-3">
            <label class="flex flex-1 flex-col gap-1.5">
              <span class="text-xs font-medium"
                >Zoom · {{ Math.round(settings.zoom * 100) }}%</span
              >
              <input
                type="range"
                min="0.7"
                max="1.6"
                step="0.05"
                class="h-9 w-full"
                :value="settings.zoom"
                :style="{ accentColor: 'var(--accent)' }"
                @input="
                  update({
                    zoom: Number(($event.target as HTMLInputElement).value),
                  })
                "
              />
            </label>
            <button
              class="btn btn-outline h-9 px-3 text-xs"
              title="Reset zoom to 100%"
              @click="update({ zoom: 1 })"
            >
              <RotateCcw :size="14" />
              100%
            </button>
          </div>
          <p v-if="!isPhone" class="muted text-[11px]">
            Tip: hold Ctrl and scroll the mouse wheel anywhere in the app to
            zoom.
          </p>
        </div>
      </section>

      <!-- Weekly ad archive -->
      <section class="card p-4 sm:p-5">
        <div class="flex items-center gap-2">
          <Archive :size="17" :stroke-width="1.7" />
          <h2 class="text-[15px] font-semibold">Weekly ad archive</h2>
        </div>
        <p class="muted mt-1 text-[11px]">
          Every weekly ad is saved to disk and kept. Nothing is removed unless
          you set a retention rule here.
        </p>

        <div class="mt-4 grid gap-4 sm:grid-cols-2">
          <label class="flex flex-col gap-1.5">
            <span class="text-xs font-medium">Retention</span>
            <select
              class="input h-9"
              :value="settings.purgeMode"
              @change="
                update({
                  purgeMode: ($event.target as HTMLSelectElement)
                    .value as PurgeMode,
                })
              "
            >
              <option value="never">Keep every ad</option>
              <option value="count">Keep the last N ads</option>
              <option value="days">Delete ads older than N days</option>
            </select>
            <span class="muted text-[11px]">
              Applied after each ad update, and when you press Purge now.
            </span>
          </label>

          <label
            v-if="settings.purgeMode === 'count'"
            class="flex flex-col gap-1.5"
          >
            <span class="text-xs font-medium">Ads to keep</span>
            <input
              class="input h-9"
              type="number"
              min="1"
              max="104"
              :value="settings.purgeKeepAds"
              @change="updateNumber('purgeKeepAds', $event)"
            />
            <span class="muted text-[11px]"
              >The current ad is always kept.</span
            >
          </label>
          <label
            v-else-if="settings.purgeMode === 'days'"
            class="flex flex-col gap-1.5"
          >
            <span class="text-xs font-medium">Days to keep</span>
            <input
              class="input h-9"
              type="number"
              min="7"
              max="3650"
              :value="settings.purgeAfterDays"
              @change="updateNumber('purgeAfterDays', $event)"
            />
            <span class="muted text-[11px]"
              >The current ad is always kept.</span
            >
          </label>
        </div>

        <div class="mt-4 flex flex-wrap items-center gap-2">
          <button
            class="btn btn-outline h-9 px-3 text-xs"
            :disabled="settings.purgeMode === 'never'"
            :title="
              settings.purgeMode === 'never'
                ? 'Pick a retention rule first'
                : 'Apply the retention rule now'
            "
            @click="purgeAds"
          >
            <Trash2 :size="14" />
            Purge now
          </button>
          <span class="muted text-xs">
            {{ adsInfo?.count ?? 0 }} saved ·
            {{ formatBytes(adsInfo?.totalBytes ?? 0) }}
          </span>
        </div>

        <div
          v-if="adsInfo?.ads.length"
          class="mt-4 max-h-64 overflow-y-auto rounded-lg border border-[var(--border)]"
        >
          <div
            v-for="ad in adsInfo.ads"
            :key="ad.id"
            class="flex items-center justify-between gap-3 border-b border-[var(--border)] px-3 py-2 last:border-b-0"
          >
            <div class="min-w-0">
              <p class="truncate text-xs font-medium">
                {{ ad.label }}
                <span v-if="ad.current" class="muted">· current</span>
              </p>
              <p class="muted truncate text-[11px]">
                {{ retailerName(ad.retailer) || "Publix" }} · Store
                {{ ad.storeNumber }} · {{ ad.total }} products · saved
                {{ savedLabel(ad.fetchedAt) }}
              </p>
            </div>
            <span class="muted shrink-0 text-[11px]">
              {{ formatBytes(ad.bytes) }}
            </span>
          </div>
        </div>
        <p v-else class="muted mt-4 text-xs">No ads saved yet.</p>
        <p
          class="muted mt-2 truncate text-[11px]"
          :title="adsInfo?.filePath"
        >
          {{ adsInfo?.filePath }}
        </p>
      </section>

      <!-- Account -->
      <section class="card p-4 sm:p-5">
        <AccountPanel />
      </section>

      <!-- Updates -->
      <section class="card p-4 sm:p-5">
        <div class="flex items-center gap-2">
          <Download :size="17" :stroke-width="1.7" />
          <h2 class="text-[15px] font-semibold">Updates</h2>
        </div>
        <p class="muted mt-1 text-[11px]">
          Version {{ snapshot?.version ?? "—" }}.
          {{
            isAndroid
              ? "Android installs new versions from the release page."
              : "The desktop app can update itself from GitHub Releases."
          }}
        </p>

        <div class="mt-3 flex flex-col gap-3">
          <label class="flex items-center justify-between gap-4">
            <span class="text-sm">Check for updates automatically</span>
            <Toggle
              :model-value="settings.autoUpdate"
              label="Automatic update checks"
              @update:model-value="update({ autoUpdate: $event })"
            />
          </label>
          <label class="flex flex-col gap-1.5 sm:max-w-xs">
            <span class="text-xs font-medium">How often</span>
            <select
              class="input h-9"
              :value="settings.updateIntervalHours"
              @change="
                update({
                  updateIntervalHours: Number(
                    ($event.target as HTMLSelectElement).value,
                  ),
                })
              "
            >
              <option v-for="hours in updateIntervals" :key="hours" :value="hours">
                Every {{ hours }} {{ hours === 1 ? "hour" : "hours" }}
              </option>
            </select>
          </label>
          <div class="flex flex-wrap items-center gap-2">
            <button
              class="btn btn-outline h-9 px-3 text-xs"
              :disabled="checkingUpdate"
              @click="checkForUpdate"
            >
              <RefreshCw :size="14" :class="{ 'animate-spin': checkingUpdate }" />
              Check now
            </button>
            <span v-if="updateInfo?.available" class="text-xs font-medium" :style="{ color: 'var(--accent)' }">
              Version {{ updateInfo.latest }} is available
            </span>
            <span v-else-if="updateError" class="text-xs" style="color: #dc2626">
              {{ updateError }}
            </span>
            <span v-else-if="!checkingUpdate" class="muted text-xs">
              You are up to date.
            </span>
          </div>
          <button
            v-if="updateInfo?.available"
            class="btn btn-primary h-9 self-start px-3 text-xs"
            :disabled="installingUpdate"
            @click="installUpdate"
          >
            {{ isAndroid ? "Open the release page" : "Install and restart" }}
          </button>
        </div>
      </section>

      <!-- Data -->
      <section class="card p-4 sm:p-5">
        <div class="flex items-center gap-2">
          <Database :size="17" :stroke-width="1.7" />
          <h2 class="text-[15px] font-semibold">Data &amp; app</h2>
        </div>
        <div class="mt-3 grid gap-2 text-sm sm:grid-cols-2">
          <p class="muted">
            Store <span class="text-[var(--text)]">{{ settings.storeNumber }}</span>
          </p>
          <p class="muted">
            Ad week
            <span class="text-[var(--text)]">{{
              snapshot?.ads[0]?.label ?? "—"
            }}</span>
          </p>
          <p class="muted">
            Ad products
            <span class="text-[var(--text)]">{{
              snapshot?.items.length ?? 0
            }}</span>
          </p>
          <p class="muted">
            Watched products
            <span class="text-[var(--text)]">{{
              snapshot?.watchlist.length ?? 0
            }}</span>
          </p>
        </div>
        <div class="mt-4 flex flex-wrap items-center gap-2">
          <button
            class="btn btn-outline h-9 px-3 text-xs"
            @click="aboutOpen = true"
          >
            <Info :size="14" />
            About
          </button>
          <button
            class="btn btn-outline h-9 px-3 text-xs hover:!text-red-400"
            @click="quit"
          >
            <Power :size="14" />
            {{ isAndroid ? "Close app" : "Quit app" }}
          </button>
        </div>
      </section>

      <p class="muted flex items-center gap-2 pb-2 text-xs">
        <Bell :size="13" />
        {{
          isAndroid
            ? "Notifications appear when a watched product shows up in a new ad, even while the app is closed."
            : "Notifications appear as Windows toasts when a watched product shows up in a new ad."
        }}
      </p>
    </div>

    <StorePicker
      v-if="storePicker"
      @close="storePicker = false"
      @select="pickStore"
    />
  </div>
</template>
