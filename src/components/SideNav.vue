<script setup lang="ts">
import {
  ClipboardList,
  ClockFading,
  Info,
  RefreshCw,
  Settings as SettingsIcon,
  ShoppingBag,
  Sparkles,
} from "@lucide/vue";
import { aboutOpen, busy, goTab, refresh, snapshot, tab } from "../store";
import type { Tab } from "../types";

const track: { id: Tab; label: string; icon: unknown }[] = [
  { id: "specials", label: "Weekly Ad", icon: ShoppingBag },
  { id: "matches", label: "Matches", icon: Sparkles },
  { id: "watchlist", label: "Watchlist", icon: ClipboardList },
  { id: "history", label: "History", icon: ClockFading },
];
</script>

<template>
  <aside class="flex w-[238px] shrink-0 flex-col gap-1">
    <button
      class="btn btn-primary mt-1 h-10 w-full"
      :disabled="busy || snapshot?.refreshing"
      @click="refresh"
    >
      <RefreshCw
        :size="16"
        :class="{ 'animate-spin': busy || snapshot?.refreshing }"
      />
      {{ busy || snapshot?.refreshing ? "Checking…" : "Refresh ad" }}
    </button>

    <p class="muted mt-4 px-3 text-[11px] font-medium uppercase tracking-wider">
      Track
    </p>

    <nav class="flex flex-col gap-1">
      <button
        v-for="entry in track"
        :key="entry.id"
        class="flex h-11 items-center gap-3 rounded-xl px-3 text-sm transition-colors duration-100"
        :class="
          tab === entry.id
            ? 'bg-[var(--hover)] font-semibold'
            : 'hover:bg-[var(--hover)]'
        "
        @click="goTab(entry.id)"
      >
        <component :is="entry.icon" :size="19" :stroke-width="1.7" />
        <span class="flex-1 text-left">{{ entry.label }}</span>
        <span
          v-if="entry.id === 'matches' && snapshot?.matches"
          class="chip"
          :style="{ background: 'var(--accent-soft)', color: 'var(--accent)' }"
        >
          {{ snapshot.matches }}
        </span>
      </button>
    </nav>

    <p class="muted mt-4 px-3 text-[11px] font-medium uppercase tracking-wider">
      Preferences
    </p>

    <nav class="flex flex-col gap-1">
      <button
        class="flex h-11 items-center gap-3 rounded-xl px-3 text-sm transition-colors duration-100"
        :class="
          tab === 'settings'
            ? 'bg-[var(--hover)] font-semibold'
            : 'hover:bg-[var(--hover)]'
        "
        @click="goTab('settings')"
      >
        <SettingsIcon :size="19" :stroke-width="1.7" />
        <span class="flex-1 text-left">Settings</span>
      </button>
      <button
        class="flex h-11 items-center gap-3 rounded-xl px-3 text-sm transition-colors duration-100 hover:bg-[var(--hover)]"
        @click="aboutOpen = true"
      >
        <Info :size="19" :stroke-width="1.7" />
        <span class="flex-1 text-left">About</span>
      </button>
    </nav>

    <div class="mt-auto px-3 pb-1 text-xs">
      <p class="muted">Last checked {{ snapshot?.lastCheckedLabel ?? "—" }}</p>
      <p class="muted mt-1">Version {{ snapshot?.version ?? "1.0.0" }}</p>
    </div>
  </aside>
</template>
