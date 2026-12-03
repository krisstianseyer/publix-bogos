<script setup lang="ts">
import { Info, RefreshCw, ShoppingBag } from "@lucide/vue";
import { aboutOpen, busy, refresh, snapshot } from "../store";
</script>

<template>
  <header
    class="shrink-0 border-b border-[var(--border)] bg-[var(--panel)]"
    style="padding-top: var(--inset-top)"
  >
    <div class="flex h-14 items-center gap-3 px-4">
      <span
        class="grid h-8 w-8 shrink-0 place-items-center rounded-lg"
        :style="{ background: 'var(--accent)', color: 'var(--accent-contrast)' }"
      >
        <ShoppingBag :size="17" :stroke-width="2.2" />
      </span>
      <div class="min-w-0 flex-1">
        <p class="truncate text-[13px] font-semibold leading-tight">
          Publix BOGOs
        </p>
        <p class="muted truncate text-[11px] leading-tight">
          {{
            snapshot?.ad
              ? `Store ${snapshot.settings.storeNumber} · ${snapshot.ad.label}`
              : snapshot
                ? `Store ${snapshot.settings.storeNumber} · no ad yet`
                : "Loading…"
          }}
        </p>
      </div>
      <button
        class="grid h-10 w-10 place-items-center rounded-lg text-[var(--text)] transition-colors active:bg-[var(--hover)] disabled:opacity-50"
        :disabled="busy || snapshot?.refreshing"
        title="Refresh ad"
        aria-label="Refresh ad"
        @click="refresh"
      >
        <RefreshCw
          :size="19"
          :class="{ 'animate-spin': busy || snapshot?.refreshing }"
        />
      </button>
      <button
        class="grid h-10 w-10 place-items-center rounded-lg text-[var(--muted)] transition-colors active:bg-[var(--hover)]"
        title="About"
        aria-label="About"
        @click="aboutOpen = true"
      >
        <Info :size="19" :stroke-width="1.8" />
      </button>
    </div>
  </header>
</template>
