<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import { ClockFading, ChevronRight, RefreshCw, Search, ShoppingBag } from "@lucide/vue";
import {
  busy,
  history,
  imageSrc,
  loadHistory,
  openProduct,
  refresh,
  retailerName,
  snapshot,
} from "../store";
import type { ProductHistory } from "../types";

const query = ref("");
const currentOnly = ref(false);
// null means every store; otherwise only that store's saved products show.
const storeFilter = ref<string | null>(null);
const failed = ref(new Set<string>());

onMounted(loadHistory);
watch(() => snapshot.value?.lastChecked, loadHistory);
watch(() => snapshot.value?.settings.storeNumber, loadHistory);
// A different set of retailers also means a different archive.
watch(() => snapshot.value?.ads.length, loadHistory);

const products = computed(() => history.value ?? []);

const stores = computed(() => {
  const seen = new Set<string>();
  for (const product of products.value) {
    if (product.retailer) seen.add(product.retailer);
  }
  return [...seen];
});

const rows = computed(() => {
  const q = query.value.trim().toLowerCase();
  return products.value.filter((product) => {
    if (currentOnly.value && !product.inCurrent) return false;
    if (storeFilter.value && product.retailer !== storeFilter.value) {
      return false;
    }
    if (!q) return true;
    return `${product.title} ${product.brand} ${product.department}`
      .toLowerCase()
      .includes(q);
  });
});

const adWeeks = computed(() => {
  const seen = new Set<string>();
  for (const product of products.value) {
    for (const week of product.weeks) seen.add(week.endDate);
  }
  return seen.size;
});

const stats = computed(() => [
  { label: "Products tracked", value: products.value.length },
  { label: "Ad weeks saved", value: adWeeks.value },
  {
    label: "In this week's ad",
    value: products.value.filter((product) => product.inCurrent).length,
  },
]);

function meta(product: ProductHistory): string {
  return [product.brand, product.department].filter(Boolean).join(" · ");
}

function bestAmount(product: ProductHistory): string {
  if (!product.bestSaving) return "";
  const amount = product.bestSaving.match(/\$[\d.,]+/);
  return amount ? `Best ${amount[0]}` : "";
}

/** One line from the newest saved week, so a row still hints at its offer. */
function latest(product: ProductHistory): string {
  const week = product.weeks[0];
  if (!week) return "No saved week yet";
  return [week.label, week.deal, week.saving].filter(Boolean).join(" · ");
}

async function runRefresh() {
  await refresh();
  await loadHistory();
}
</script>

<template>
  <div class="px-4 py-5 sm:px-8 sm:py-7">
    <div class="flex flex-wrap items-start justify-between gap-4">
      <div class="min-w-0 flex-1">
        <p class="muted text-[11px] font-medium uppercase tracking-wider">
          Saved ad archive · all stores
        </p>
        <h1
          class="mt-1 text-[22px] font-semibold leading-tight tracking-tight sm:text-[28px]"
        >
          Product history
        </h1>
        <p class="muted mt-1 text-sm">
          Every product in the saved weekly ads, watched or not, with all the
          weeks it appeared and the best saving each time.
        </p>
      </div>
      <button
        class="btn btn-primary h-10 px-4"
        :disabled="busy || snapshot?.refreshing"
        @click="runRefresh"
      >
        <RefreshCw
          :size="16"
          :class="{ 'animate-spin': busy || snapshot?.refreshing }"
        />
        Refresh ad
      </button>
    </div>

    <div class="mt-6 grid grid-cols-3 gap-3">
      <div v-for="stat in stats" :key="stat.label" class="card px-4 py-3">
        <p class="muted text-[11px] font-medium uppercase tracking-wider">
          {{ stat.label }}
        </p>
        <p class="mt-1 truncate text-[19px] font-semibold leading-tight">
          {{ stat.value }}
        </p>
      </div>
    </div>

    <div class="mt-5 flex flex-wrap items-center gap-2">
      <div class="relative min-w-[220px] flex-1">
        <Search
          :size="15"
          class="muted pointer-events-none absolute left-3 top-1/2 -translate-y-1/2"
        />
        <input
          v-model="query"
          class="input h-10 pl-9"
          placeholder="Search every saved product"
        />
      </div>
      <button
        class="btn h-9 border px-3 text-xs"
        :class="
          currentOnly
            ? 'border-transparent font-semibold'
            : 'border-[var(--border)] muted'
        "
        :style="
          currentOnly
            ? { background: 'var(--accent-soft)', color: 'var(--accent)' }
            : undefined
        "
        @click="currentOnly = !currentOnly"
      >
        This week only
      </button>
    </div>

    <div
      v-if="stores.length > 1"
      class="mt-3 flex flex-wrap items-center gap-2"
      role="group"
      aria-label="Filter history by store"
    >
      <button
        class="btn h-8 border px-3 text-xs"
        :class="
          storeFilter === null
            ? 'border-transparent font-semibold'
            : 'border-[var(--border)] muted'
        "
        :style="
          storeFilter === null
            ? { background: 'var(--accent-soft)', color: 'var(--accent)' }
            : undefined
        "
        :aria-pressed="storeFilter === null"
        @click="storeFilter = null"
      >
        All stores
      </button>
      <button
        v-for="id in stores"
        :key="id"
        class="btn h-8 border px-3 text-xs"
        :class="
          storeFilter === id
            ? 'border-transparent font-semibold'
            : 'border-[var(--border)] muted'
        "
        :style="
          storeFilter === id
            ? { background: 'var(--accent-soft)', color: 'var(--accent)' }
            : undefined
        "
        :aria-pressed="storeFilter === id"
        @click="storeFilter = id"
      >
        {{ retailerName(id) }}
      </button>
    </div>

    <div v-if="rows.length" class="mt-4 flex flex-col gap-3">
      <article
        v-for="product in rows"
        :key="product.key"
        class="card flex cursor-pointer gap-3 p-3 transition-colors duration-100 hover:border-[var(--muted)]"
        tabindex="0"
        :title="`See the history of ${product.title}`"
        @click="openProduct(product)"
        @keydown.enter="openProduct(product)"
      >
        <div
          class="grid h-[56px] w-[56px] shrink-0 place-items-center overflow-hidden rounded-lg border border-[var(--border)] bg-[var(--shell)] sm:h-[64px] sm:w-[64px]"
        >
          <img
            v-if="product.imageUrl && !failed.has(product.key)"
            :src="imageSrc(product.imageUrl)"
            :alt="product.title"
            class="h-full w-full object-contain p-1.5"
            loading="lazy"
            @error="failed.add(product.key)"
          />
          <ShoppingBag v-else :size="20" class="muted" :stroke-width="1.4" />
        </div>

        <div class="flex min-w-0 flex-1 flex-col">
          <div class="flex flex-wrap items-center gap-1.5">
            <h3
              class="min-w-0 flex-1 truncate text-[14px] font-semibold leading-snug sm:text-[15px]"
              :title="product.title"
            >
              {{ product.title }}
            </h3>
            <span
              v-if="product.inCurrent"
              class="chip shrink-0 border border-[var(--border)] muted"
            >
              In this week's ad
            </span>
            <span
              v-if="bestAmount(product)"
              class="chip shrink-0 border border-[var(--border)] muted"
              :title="product.bestSaving ?? ''"
            >
              {{ bestAmount(product) }}
            </span>
          </div>
          <p v-if="meta(product)" class="muted mt-0.5 truncate text-xs">
            {{ meta(product) }}
          </p>
          <p class="muted mt-1 truncate text-[11px]">
            <span class="uppercase tracking-wide">{{ retailerName(product.retailer) }}</span>
            · {{ latest(product) }}
          </p>
        </div>

        <div class="flex shrink-0 items-center gap-1">
          <div class="text-right">
            <p class="muted text-[10px] font-medium uppercase tracking-wider">
              {{ product.weeksSeen === 1 ? "Week" : "Weeks" }}
            </p>
            <p class="text-[17px] font-semibold leading-tight">
              {{ product.weeksSeen }}
            </p>
          </div>
          <ChevronRight :size="16" class="muted" />
        </div>
      </article>
    </div>

    <div
      v-else
      class="mt-10 flex flex-col items-center justify-center gap-3 py-14 text-center"
    >
      <ClockFading :size="40" :stroke-width="1.2" class="muted" />
      <p class="muted max-w-sm text-sm">
        {{
          products.length
            ? "No saved product matches your filters."
            : "No history yet. Refresh the ad and every product in it is kept here, week after week."
        }}
      </p>
      <button
        v-if="!products.length"
        class="btn btn-outline h-9 px-4 text-xs"
        @click="runRefresh"
      >
        Refresh ad
      </button>
    </div>
  </div>
</template>
