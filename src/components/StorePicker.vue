<script setup lang="ts">
import { ref } from "vue";
import { LocateFixed, MapPin, Search, X } from "@lucide/vue";
import { requestPermissions, getCurrentPosition } from "@tauri-apps/plugin-geolocation";
import { isAndroid } from "../lib/platform";
import {
  approximateStores,
  nearbyStores,
  searchStores,
  snapshot,
} from "../store";
import type { StoreResult } from "../types";

const emit = defineEmits<{ close: []; select: [store: StoreResult] }>();

const query = ref("");
const results = ref<StoreResult[]>([]);
const searching = ref(false);
const locating = ref(false);
const error = ref("");

async function search() {
  const value = query.value.trim();
  if (!value || searching.value) return;
  searching.value = true;
  error.value = "";
  try {
    results.value = await searchStores(value);
  } catch (reason) {
    results.value = [];
    error.value = String(reason);
  } finally {
    searching.value = false;
  }
}

async function useLocation() {
  if (locating.value) return;
  locating.value = true;
  error.value = "";
  try {
    if (isAndroid) {
      const permissions = await requestPermissions(["location"]);
      if (permissions.location !== "granted") {
        throw new Error("Location permission was denied.");
      }
      const position = await getCurrentPosition();
      results.value = await nearbyStores(
        position.coords.latitude,
        position.coords.longitude,
      );
    } else {
      results.value = await approximateStores();
    }
  } catch (reason) {
    results.value = [];
    error.value = String(reason?.toString?.() ?? reason);
  } finally {
    locating.value = false;
  }
}

function choose(store: StoreResult) {
  emit("select", store);
}

function distance(store: StoreResult) {
  if (store.distance === null || store.distance === undefined) return "";
  const miles = store.distance < 1 ? store.distance.toFixed(1) : store.distance.toFixed(1);
  return `${miles} mi`;
}
</script>

<template>
  <div
    class="fixed inset-0 z-40 grid place-items-center bg-black/40 p-4 sm:p-6"
    @click.self="emit('close')"
  >
    <div class="card flex max-h-[85vh] w-full max-w-lg flex-col p-4 sm:p-6">
      <div class="flex items-start justify-between gap-4">
        <div>
          <p class="muted text-[11px] font-medium uppercase tracking-wider">
            Store finder
          </p>
          <h2 class="mt-1 text-xl font-semibold tracking-tight">
            Choose your Publix
          </h2>
          <p class="muted mt-0.5 text-xs">
            Currently store {{ snapshot?.settings.storeNumber ?? "—" }}. Weekly
            ads differ by store.
          </p>
        </div>
        <button
          class="grid h-9 w-9 place-items-center rounded-md text-[var(--muted)] hover:bg-[var(--hover)] hover:text-[var(--text)]"
          title="Close"
          @click="emit('close')"
        >
          <X :size="16" />
        </button>
      </div>

      <div class="mt-4 flex gap-2">
        <input
          v-model="query"
          class="input h-10"
          placeholder="ZIP code, or city and state (Orlando, FL)"
          @keydown.enter="search"
        />
        <button
          class="btn btn-primary h-10 shrink-0 px-3 text-xs"
          :disabled="!query.trim() || searching"
          @click="search"
        >
          <Search :size="15" />
          Search
        </button>
      </div>

      <button
        class="btn btn-outline mt-2 h-10 text-xs"
        :disabled="locating"
        @click="useLocation"
      >
        <LocateFixed :size="15" />
        {{ locating ? "Looking around…" : "Use my location" }}
      </button>

      <p v-if="error" class="mt-3 text-xs" style="color: #dc2626">
        {{ error }}
      </p>

      <div class="-mx-1 mt-3 min-h-0 flex-1 overflow-y-auto">
        <button
          v-for="store in results"
          :key="store.storeNumber"
          class="flex w-full items-start gap-2 rounded-lg px-2 py-2.5 text-left transition-colors hover:bg-[var(--hover)]"
          @click="choose(store)"
        >
          <MapPin :size="16" class="mt-0.5 shrink-0 text-[var(--muted)]" />
          <span class="min-w-0 flex-1">
            <span class="flex items-baseline gap-2">
              <span class="truncate text-sm font-medium">{{ store.name }}</span>
              <span
                v-if="distance(store)"
                class="muted shrink-0 text-[11px]"
                >{{ distance(store) }}</span
              >
            </span>
            <span class="muted block truncate text-xs">
              {{ store.street }} · {{ store.city }}, {{ store.state }}
              {{ store.zip.split("-")[0] }} · #{{ store.storeNumber }}
            </span>
          </span>
        </button>
      </div>

      <p v-if="!results.length && !error" class="muted mt-3 text-xs">
        Type a ZIP or a city and state, or use your location. Publix stores are
        in the southeast US.
      </p>
    </div>
  </div>
</template>
