<script setup lang="ts">
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Minus, ShoppingBag, Square, X } from "@lucide/vue";
import { snapshot } from "../store";

const win = getCurrentWindow();

async function toggleMaximize() {
  if (await win.isMaximized()) {
    await win.unmaximize();
  } else {
    await win.maximize();
  }
}
</script>

<template>
  <header
    class="flex h-10 shrink-0 items-center gap-3 pl-3 pr-1"
    data-tauri-drag-region
    @dblclick="toggleMaximize"
  >
    <div class="flex items-center gap-2" data-tauri-drag-region>
      <span
        class="grid h-6 w-6 place-items-center rounded-md"
        :style="{ background: 'var(--accent)', color: 'var(--accent-contrast)' }"
      >
        <ShoppingBag :size="14" :stroke-width="2.2" />
      </span>
      <span class="text-[13px] font-semibold tracking-tight">Publix BOGOs</span>
      <span
        class="chip"
        :style="{ background: 'var(--accent-soft)', color: 'var(--accent)' }"
        >BOGO</span
      >
    </div>

    <div class="flex-1" data-tauri-drag-region />

    <div class="muted truncate text-xs" data-tauri-drag-region>
      {{
        snapshot?.ads.length
          ? `${snapshot.ads.length} stores · ${snapshot.ads[0].label}`
          : "No ad loaded yet"
      }}
    </div>

    <div class="flex-1" data-tauri-drag-region />

    <div class="flex items-center gap-0.5">
      <button
        class="grid h-8 w-9 place-items-center rounded-md text-[var(--muted)] transition-colors hover:bg-[var(--hover)] hover:text-[var(--text)]"
        title="Minimize"
        @click="win.minimize()"
      >
        <Minus :size="15" />
      </button>
      <button
        class="grid h-8 w-9 place-items-center rounded-md text-[var(--muted)] transition-colors hover:bg-[var(--hover)] hover:text-[var(--text)]"
        title="Maximize"
        @click="toggleMaximize"
      >
        <Square :size="13" />
      </button>
      <button
        class="grid h-8 w-9 place-items-center rounded-md text-[var(--muted)] transition-colors hover:bg-red-500/90 hover:text-white"
        title="Close to tray"
        @click="win.close()"
      >
        <X :size="15" />
      </button>
    </div>
  </header>
</template>
