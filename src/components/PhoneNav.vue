<script setup lang="ts">
import {
  ClipboardList,
  ClockFading,
  Settings as SettingsIcon,
  ShoppingBag,
  Sparkles,
} from "@lucide/vue";
import { goTab, snapshot, tab } from "../store";
import type { Tab } from "../types";

const entries: { id: Tab; label: string; icon: unknown }[] = [
  { id: "specials", label: "Weekly Ad", icon: ShoppingBag },
  { id: "matches", label: "Matches", icon: Sparkles },
  { id: "watchlist", label: "Watchlist", icon: ClipboardList },
  { id: "history", label: "History", icon: ClockFading },
  { id: "settings", label: "Settings", icon: SettingsIcon },
];
</script>

<template>
  <nav
    class="flex shrink-0 items-stretch border-t border-[var(--border)] bg-[var(--panel)]"
    style="padding-bottom: var(--inset-bottom)"
  >
    <button
      v-for="entry in entries"
      :key="entry.id"
      class="relative flex min-h-[56px] flex-1 flex-col items-center justify-center gap-1 px-1 py-1.5 text-[11px] transition-colors"
      :class="tab === entry.id ? 'font-semibold' : 'muted'"
      :style="tab === entry.id ? { color: 'var(--accent)' } : undefined"
      :aria-current="tab === entry.id ? 'page' : undefined"
      @click="goTab(entry.id)"
    >
      <component :is="entry.icon" :size="21" :stroke-width="1.7" />
      <span>{{ entry.label }}</span>
      <span
        v-if="entry.id === 'matches' && snapshot?.matches"
        class="absolute right-1/4 top-1 grid h-4 min-w-4 place-items-center rounded-full px-1 text-[9px] font-semibold leading-none"
        :style="{
          background: 'var(--accent)',
          color: 'var(--accent-contrast)',
        }"
      >
        {{ snapshot.matches }}
      </span>
    </button>
  </nav>
</template>
