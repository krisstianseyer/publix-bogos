<script setup lang="ts">
import { computed, ref } from "vue";
import { ExternalLink, ShoppingBag, Sparkles } from "@lucide/vue";
import { openUrl } from "@tauri-apps/plugin-opener";
import type { BogoItem } from "../types";

const props = defineProps<{ item: BogoItem }>();
const imageFailed = ref(false);
const matched = computed(() => props.item.matchedWatchIds.length > 0);
const dates = computed(() => {
  if (!props.item.startLabel && !props.item.endLabel) return "";
  return `${props.item.startLabel} – ${props.item.endLabel}`;
});
</script>

<template>
  <article
    class="card flex gap-4 p-4 transition-colors duration-100"
    :class="matched ? 'ring-1' : 'hover:border-[var(--muted)]'"
    :style="matched ? { '--tw-ring-color': 'var(--accent)' } : undefined"
  >
    <div
      class="grid h-[92px] w-[92px] shrink-0 place-items-center overflow-hidden rounded-lg border border-[var(--border)] bg-[var(--shell)]"
    >
      <img
        v-if="item.imageUrl && !imageFailed"
        :src="item.imageUrl"
        :alt="item.title"
        class="h-full w-full object-contain p-1.5"
        loading="lazy"
        @error="imageFailed = true"
      />
      <ShoppingBag v-else :size="26" class="muted" :stroke-width="1.4" />
    </div>

    <div class="flex min-w-0 flex-1 flex-col">
      <div class="flex flex-wrap items-center gap-1.5">
        <span
          class="chip"
          :style="{ background: 'var(--accent-soft)', color: 'var(--accent)' }"
        >
          {{ item.deal }}
        </span>
        <span v-if="item.requiresCoupon" class="chip border border-[var(--border)] muted">
          Digital coupon
        </span>
        <span v-if="item.sneakPeek" class="chip border border-[var(--border)] muted">
          Starts {{ item.startLabel }}
        </span>
      </div>

      <h3 class="mt-1.5 line-clamp-2 text-[15px] font-semibold leading-snug">
        {{ item.title }}
      </h3>

      <p class="muted mt-0.5 truncate text-xs">
        <span v-if="item.brand">{{ item.brand }}</span>
        <span v-if="item.brand && item.department"> · </span>
        <span v-if="item.department">{{ item.department }}</span>
        <span v-if="(item.brand || item.department) && dates"> · </span>
        <span v-if="dates">{{ dates }}</span>
      </p>

      <p v-if="item.description" class="muted mt-1 line-clamp-1 text-xs">
        {{ item.description }}
      </p>

      <div class="mt-auto flex items-center justify-between gap-2 pt-2">
        <span
          v-if="matched"
          class="inline-flex items-center gap-1.5 text-xs font-medium"
          :style="{ color: 'var(--accent)' }"
        >
          <Sparkles :size="13" />
          Watching: {{ item.matchedWatchNames.join(", ") }}
        </span>
        <span v-else class="muted text-[11px]">
          {{ item.additionalInfo || "Weekly ad BOGO" }}
        </span>

        <button
          class="grid h-7 w-7 shrink-0 place-items-center rounded-md text-[var(--muted)] transition-colors hover:bg-[var(--hover)] hover:text-[var(--text)]"
          title="Open the Publix weekly ad"
          @click="openUrl('https://www.publix.com/savings/weekly-ad')"
        >
          <ExternalLink :size="14" />
        </button>
      </div>
    </div>
  </article>
</template>
