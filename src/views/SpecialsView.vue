<script setup lang="ts">
import { computed, ref } from "vue";
import { RefreshCw, Search, ShoppingBag } from "@lucide/vue";
import ItemCard from "../components/ItemCard.vue";
import { busy, goTab, refresh, snapshot } from "../store";

const query = ref("");
const matchesOnly = ref(false);
const includeCoupons = ref(true);

const items = computed(() => snapshot.value?.items ?? []);
const bogoCount = computed(() => items.value.filter((item) => item.bogo).length);

const filtered = computed(() => {
  const q = query.value.trim().toLowerCase();
  return items.value
    .filter((item) => {
      if (matchesOnly.value && item.matchedWatchIds.length === 0) return false;
      if (!includeCoupons.value && item.requiresCoupon) return false;
      if (!q) return true;
      return `${item.title} ${item.brand} ${item.deal} ${item.department}`
        .toLowerCase()
        .includes(q);
    })
    .sort(
      (a, b) =>
        Number(b.matchedWatchIds.length > 0) -
          Number(a.matchedWatchIds.length > 0) ||
        Number(b.bogo) - Number(a.bogo) ||
        a.title.localeCompare(b.title),
    );
});

const stats = computed(() => [
  { label: "Ad products", value: items.value.length },
  { label: "BOGO offers", value: bogoCount.value },
  { label: "Your matches", value: snapshot.value?.matches ?? 0 },
  { label: "Watching", value: snapshot.value?.watchlist.length ?? 0 },
  { label: "Last check", value: snapshot.value?.lastCheckedLabel ?? "—" },
]);
</script>

<template>
  <div class="px-4 py-5 sm:px-8 sm:py-7">
    <div class="flex flex-wrap items-start justify-between gap-4">
      <div>
        <p class="muted text-[11px] font-medium uppercase tracking-wider">
          Publix weekly ad · Store {{ snapshot?.settings.storeNumber }}
        </p>
        <h1
          class="mt-1 text-[22px] font-semibold leading-tight tracking-tight sm:text-[28px]"
        >
          This week's ad
        </h1>
        <p class="muted mt-1 text-sm">
          <template v-if="snapshot?.ad">
            Ad week {{ snapshot.ad.label }} · {{ items.length }} products ·
            {{ bogoCount }} buy-one-get-one
          </template>
          <template v-else> No ad data yet — refresh to pull this week's ad. </template>
        </p>
      </div>
      <button
        class="btn btn-primary h-10 px-4"
        :disabled="busy || snapshot?.refreshing"
        @click="refresh"
      >
        <RefreshCw
          :size="16"
          :class="{ 'animate-spin': busy || snapshot?.refreshing }"
        />
        Refresh ad
      </button>
    </div>

    <div class="mt-6 grid grid-cols-2 gap-3 lg:grid-cols-5">
      <div v-for="stat in stats" :key="stat.label" class="card px-4 py-3">
        <p class="muted text-[11px] font-medium uppercase tracking-wider">
          {{ stat.label }}
        </p>
        <p
          class="mt-1 truncate leading-tight"
          :class="
            stat.label === 'Last check'
              ? 'text-[13px] font-medium'
              : 'text-[19px] font-semibold'
          "
        >
          {{ stat.value }}
        </p>
      </div>
    </div>

    <div
      v-if="snapshot?.error"
      class="mt-4 rounded-xl border px-4 py-3 text-sm"
      style="border-color: var(--border); background: var(--accent-soft)"
    >
      {{ snapshot.error }}
    </div>

    <div
      v-if="snapshot && snapshot.watchlist.length === 0"
      class="card mt-4 flex flex-wrap items-center justify-between gap-3 px-4 py-3"
    >
      <span class="text-sm">
        Tap the bookmark on any ad product to watch it every week — entries stay
        until you remove them.
      </span>
      <button class="btn btn-outline h-8 px-3 text-xs" @click="goTab('watchlist')">
        Open watchlist
      </button>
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
          placeholder="Search the weekly ad"
        />
      </div>
      <button
        class="btn h-9 border px-3 text-xs"
        :class="
          matchesOnly
            ? 'border-transparent font-semibold'
            : 'border-[var(--border)] muted'
        "
        :style="
          matchesOnly
            ? { background: 'var(--accent-soft)', color: 'var(--accent)' }
            : undefined
        "
        @click="matchesOnly = !matchesOnly"
      >
        Watched only
      </button>
      <button
        class="btn h-9 border px-3 text-xs"
        :class="
          includeCoupons
            ? 'border-[var(--border)] muted'
            : 'border-transparent font-semibold'
        "
        :style="
          !includeCoupons
            ? { background: 'var(--accent-soft)', color: 'var(--accent)' }
            : undefined
        "
        @click="includeCoupons = !includeCoupons"
      >
        {{ includeCoupons ? "Coupons included" : "Coupons excluded" }}
      </button>
    </div>

    <div
      v-if="filtered.length"
      class="mt-4 grid grid-cols-1 gap-3 lg:grid-cols-2"
    >
      <ItemCard v-for="item in filtered" :key="item.id" :item="item" />
    </div>

    <div
      v-else
      class="mt-10 flex flex-col items-center justify-center gap-3 py-14 text-center"
    >
      <ShoppingBag :size="40" :stroke-width="1.2" class="muted" />
      <p class="muted text-sm">
        {{
          items.length
            ? "No ad products match your filters."
            : "No ad data yet. Refresh to pull this week's Publix ad."
        }}
      </p>
      <button
        v-if="!items.length"
        class="btn btn-outline h-9 px-4 text-xs"
        @click="refresh"
      >
        Refresh ad
      </button>
    </div>
  </div>
</template>
