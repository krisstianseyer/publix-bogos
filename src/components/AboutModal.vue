<script setup lang="ts">
import { ExternalLink, X } from "@lucide/vue";
import { openUrl } from "@tauri-apps/plugin-opener";
import { snapshot } from "../store";

defineEmits<{ close: [] }>();
</script>

<template>
  <div
    class="fixed inset-0 z-40 grid place-items-center bg-black/40 p-6"
    @click.self="$emit('close')"
  >
    <div class="card w-full max-w-md p-6">
      <div class="flex items-start justify-between gap-4">
        <div>
          <p class="muted text-[11px] font-medium uppercase tracking-wider">
            About
          </p>
          <h2 class="mt-1 text-xl font-semibold tracking-tight">Publix BOGOs</h2>
          <p class="muted mt-0.5 text-xs">
            Version {{ snapshot?.version ?? "1.0.0" }}
          </p>
        </div>
        <button
          class="grid h-8 w-8 place-items-center rounded-md text-[var(--muted)] hover:bg-[var(--hover)] hover:text-[var(--text)]"
          title="Close"
          @click="$emit('close')"
        >
          <X :size="16" />
        </button>
      </div>

      <p class="mt-4 text-sm leading-relaxed">
        A small companion for Windows and Android that pulls the current Publix
        weekly ad and flags your watched products whenever they appear in it,
        buy one get one or otherwise.
      </p>

      <ul class="muted mt-3 flex flex-col gap-1.5 text-xs leading-relaxed">
        <li>• Data comes from Publix's public weekly ad service.</li>
        <li>• Watchlist matching needs every keyword in the item name.</li>
        <li>• Ads vary by store; use the store finder in Settings.</li>
        <li>
          • Not affiliated with or endorsed by Publix Super Markets. Deals and
          availability can change without notice.
        </li>
      </ul>

      <div class="mt-4 flex flex-wrap items-center gap-3 text-xs">
        <a
          class="inline-flex items-center gap-1.5 font-medium"
          :style="{ color: 'var(--accent)' }"
          href="https://github.com/krisstianseyer/publix-bogos"
          @click.prevent="openUrl('https://github.com/krisstianseyer/publix-bogos')"
        >
          <ExternalLink :size="13" />
          Source on GitHub
        </a>
        <a
          class="inline-flex items-center gap-1.5 font-medium"
          :style="{ color: 'var(--accent)' }"
          href="https://ko-fi.com/krisstian"
          @click.prevent="openUrl('https://ko-fi.com/krisstian')"
        >
          ❤️ Give Back
        </a>
      </div>

      <div class="mt-5 flex items-center justify-between gap-3">
        <button
          class="btn btn-outline h-9 px-3 text-xs"
          @click="openUrl('https://www.publix.com/savings/weekly-ad')"
        >
          <ExternalLink :size="14" />
          Publix weekly ad
        </button>
        <button class="btn btn-primary h-9 px-4 text-xs" @click="$emit('close')">
          Done
        </button>
      </div>
    </div>
  </div>
</template>
