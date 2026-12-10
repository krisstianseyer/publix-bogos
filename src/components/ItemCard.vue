<script setup lang="ts">
import { computed, ref } from "vue";
import {
  BookmarkCheck,
  BookmarkPlus,
  ExternalLink,
  ShoppingBag,
} from "@lucide/vue";
import { openUrl } from "@tauri-apps/plugin-opener";
import {
  activeRetailers,
  addWatch,
  imageSrc,
  openItemHistory,
  removeWatch,
  retailerName,
  snapshot,
} from "../store";
import type { BogoItem } from "../types";

const props = defineProps<{ item: BogoItem; showRetailer?: boolean }>();
const imageFailed = ref(false);
const imageFromNetwork = ref(false);
const pending = ref(false);
// One retailer needs no label; several do, so the cards stay readable.
const retailerVisible = computed(
  () => props.showRetailer || activeRetailers().length > 1,
);
const retailerLabel = computed(() => retailerName(props.item.retailer));
const imageSource = computed(() => {
  if (imageFromNetwork.value) return props.item.imageUrl;
  return imageSrc(props.item.imageUrl);
});
// If the local copy cannot be produced, fall back to the remote image once.
function onImageError() {
  if (!imageFromNetwork.value) imageFromNetwork.value = true;
  else imageFailed.value = true;
}
const matched = computed(() => props.item.matchedWatchIds.length > 0);
// Only an exact product entry is toggled from a card; keyword entries are
// managed from the watchlist.
const watchedId = computed(() => {
  const ids = new Set(props.item.matchedWatchIds);
  return (
    snapshot.value?.watchlist.find(
      (watch) => watch.kind === "product" && ids.has(watch.id),
    )?.id ?? null
  );
});
const dates = computed(() => {
  if (!props.item.startLabel && !props.item.endLabel) return "";
  return `${props.item.startLabel} – ${props.item.endLabel}`;
});

async function toggleWatch() {
  if (pending.value) return;
  pending.value = true;
  try {
    if (watchedId.value) await removeWatch(watchedId.value);
    else await addWatch(props.item.title, "product");
  } catch {
    /* toast already shown */
  } finally {
    pending.value = false;
  }
}

function openHistory() {
  void openItemHistory(props.item);
}
</script>

<template>
  <article
    class="card flex cursor-pointer gap-3 p-3 transition-colors duration-100 sm:gap-4 sm:p-4"
    :class="matched ? 'ring-1' : 'hover:border-[var(--muted)]'"
    :style="matched ? { '--tw-ring-color': 'var(--accent)' } : undefined"
    tabindex="0"
    :title="`See the history of ${item.title}`"
    @click="openHistory"
    @keydown.enter.self="openHistory"
  >
    <div
      class="grid h-[76px] w-[76px] shrink-0 sm:h-[92px] sm:w-[92px] place-items-center overflow-hidden rounded-lg border border-[var(--border)] bg-[var(--shell)]"
    >
      <img
        v-if="item.imageUrl && !imageFailed"
        :src="imageSource"
        :alt="item.title"
        class="h-full w-full object-contain p-1.5"
        loading="lazy"
        @error="onImageError"
      />
      <ShoppingBag v-else :size="26" class="muted" :stroke-width="1.4" />
    </div>

    <div class="flex min-w-0 flex-1 flex-col">
      <div class="flex flex-wrap items-center gap-1.5">
        <span
          v-if="item.bogo"
          class="chip"
          :style="{ background: 'var(--accent-soft)', color: 'var(--accent)' }"
        >
          {{ item.deal }}
        </span>
        <span v-else class="chip border border-[var(--border)] font-semibold">
          {{ item.deal }}
        </span>
        <span v-if="item.requiresCoupon" class="chip border border-[var(--border)] muted">
          Digital coupon
        </span>
        <span v-if="item.sneakPeek" class="chip border border-[var(--border)] muted">
          Starts {{ item.startLabel }}
        </span>
        <span
          v-if="matched"
          class="chip min-w-0 max-w-full"
          :style="{ background: 'var(--accent-soft)', color: 'var(--accent)' }"
          :title="`Watching: ${item.matchedWatchNames.join(', ')}`"
        >
          <BookmarkCheck :size="12" class="shrink-0" />
          <span class="truncate">
            Watching: {{ item.matchedWatchNames.join(", ") }}
          </span>
        </span>
      </div>

      <h3 class="mt-1.5 line-clamp-2 text-[14px] font-semibold leading-snug sm:text-[15px]">
        {{ item.title }}
      </h3>

      <p class="muted mt-0.5 truncate text-xs">
        <span v-if="retailerVisible" class="text-[10px] uppercase tracking-wide">
          {{ retailerLabel }}
        </span>
        <span v-if="retailerVisible && (item.brand || item.department || dates)">
          ·
        </span>
        <span v-if="item.brand">{{ item.brand }}</span>
        <span v-if="item.brand && item.department"> · </span>
        <span v-if="item.department">{{ item.department }}</span>
        <span v-if="(item.brand || item.department) && dates"> · </span>
        <span v-if="dates">{{ dates }}</span>
      </p>

      <p v-if="item.description" class="muted mt-1 line-clamp-1 text-xs">
        {{ item.description }}
      </p>

      <div class="mt-auto flex items-end justify-between gap-2 pt-2">
        <span class="muted min-w-0 truncate text-[11px]">
          {{ item.additionalInfo || (item.bogo ? "Weekly ad BOGO" : "Weekly ad deal") }}
        </span>

        <div class="flex shrink-0 items-center gap-1">
          <button
            class="grid h-10 w-10 shrink-0 place-items-center rounded-md transition-colors sm:h-7 sm:w-7 hover:bg-[var(--hover)] disabled:opacity-50"
            :class="watchedId ? '' : 'text-[var(--muted)] hover:text-[var(--text)]'"
            :style="
              watchedId
                ? { background: 'var(--accent-soft)', color: 'var(--accent)' }
                : undefined
            "
            :disabled="pending"
            :title="
              watchedId
                ? `Stop watching ${item.title}`
                : `Watch ${item.title} every week`
            "
            :aria-pressed="!!watchedId"
            @click.stop="toggleWatch"
          >
            <BookmarkCheck v-if="watchedId" :size="14" />
            <BookmarkPlus v-else :size="14" />
          </button>
          <button
            class="grid h-10 w-10 shrink-0 place-items-center rounded-md text-[var(--muted)] sm:h-7 sm:w-7 transition-colors hover:bg-[var(--hover)] hover:text-[var(--text)]"
            title="Open the Publix weekly ad"
            @click.stop="openUrl('https://www.publix.com/savings/weekly-ad')"
          >
            <ExternalLink :size="14" />
          </button>
        </div>
      </div>
    </div>
  </article>
</template>
