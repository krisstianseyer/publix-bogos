<script setup lang="ts">
import { computed, ref, watch } from "vue";
import {
  Bell,
  Database,
  Info,
  Palette,
  RefreshCw,
  RotateCcw,
  Store,
  Power,
} from "@lucide/vue";
import Toggle from "../components/Toggle.vue";
import { aboutOpen, busy, notify, quit, refresh, saveSettings, snapshot, testNotification } from "../store";
import type { Settings, ThemeMode } from "../types";

const settings = computed(() => snapshot.value?.settings);
const storeNumber = ref(settings.value?.storeNumber ?? "");

watch(
  () => snapshot.value?.settings.storeNumber,
  (value) => {
    if (value !== undefined) storeNumber.value = value;
  },
);

function update(patch: Partial<Settings>) {
  if (!snapshot.value) return;
  const next = { ...snapshot.value.settings, ...patch };
  snapshot.value = { ...snapshot.value, settings: next };
  saveSettings(next);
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

const themes: { id: ThemeMode; label: string }[] = [
  { id: "system", label: "System" },
  { id: "light", label: "Light" },
  { id: "dark", label: "Dark" },
];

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
</script>

<template>
  <div class="max-w-3xl px-8 py-7">
    <p class="muted text-[11px] font-medium uppercase tracking-wider">
      Preferences
    </p>
    <h1 class="mt-1 text-[28px] font-semibold leading-tight tracking-tight">
      Settings
    </h1>

    <div v-if="settings" class="mt-6 flex flex-col gap-6">
      <!-- General -->
      <section class="card p-5">
        <div class="flex items-center gap-2">
          <Store :size="17" :stroke-width="1.7" />
          <h2 class="text-[15px] font-semibold">Ad &amp; checks</h2>
        </div>

        <div class="mt-4 grid gap-4 sm:grid-cols-2">
          <label class="flex flex-col gap-1.5">
            <span class="text-xs font-medium">Publix store number</span>
            <input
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
          </label>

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
              >Checks run while the app is running, including in the tray.</span
            >
          </label>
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
            <span class="text-sm">Windows notifications for new matches</span>
            <Toggle
              :model-value="settings.notificationsEnabled"
              label="Notifications"
              @update:model-value="update({ notificationsEnabled: $event })"
            />
          </label>
          <div class="flex justify-end">
            <button
              class="btn btn-outline h-8 px-2.5 text-[11px]"
              @click="testNotification"
            >
              Send test notification
            </button>
          </div>
          <label class="flex items-center justify-between gap-4">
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

      <!-- Appearance -->
      <section class="card p-5">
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
          <p class="muted text-[11px]">
            Tip: hold Ctrl and scroll the mouse wheel anywhere in the app to
            zoom.
          </p>
        </div>
      </section>

      <!-- Data -->
      <section class="card p-5">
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
              snapshot?.ad?.label ?? "—"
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
            Quit app
          </button>
        </div>
      </section>

      <p class="muted flex items-center gap-2 pb-2 text-xs">
        <Bell :size="13" />
        Notifications appear as Windows toasts when a watched product shows up
        in a new ad.
      </p>
    </div>
  </div>
</template>
