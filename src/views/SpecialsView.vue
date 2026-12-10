<script setup lang="ts">
import { computed, ref } from "vue";
import {
  BookmarkCheck,
  BookmarkPlus,
  ExternalLink,
  RefreshCw,
  Search,
  ShoppingBag,
} from "@lucide/vue";
import { openUrl } from "@tauri-apps/plugin-opener";
import ItemCard from "../components/ItemCard.vue";
import {
  addWatch,
  busy,
  goTab,
  imageSrc,
  openItemHistory,
  refresh,
  removeWatch,
  retailerName,
  snapshot,
} from "../store";
import type { BogoItem } from "../types";

const query = ref("");
const matchesOnly = ref(false);
const includeCoupons = ref(true);
const imageFailed = ref(new Set<string>());
const watchPending = ref<string | null>(null);
// null means "All"; otherwise only that retailer's offers are shown.
const retailerFilter = ref<string | null>(null);

const items = computed(() => snapshot.value?.items ?? []);
const ads = computed(() => snapshot.value?.ads ?? []);
const adLabels = computed(() => ads.value.map((ad) => ad.label).join(" · "));
// Retailers that actually have offers in the current list, in the order they
// first appear, so the chips match what is on screen.
const retailerIds = computed(() => {
  const seen = new Set<string>();
  for (const item of items.value) if (item.retailer) seen.add(item.retailer);
  return [...seen];
});
const bogoCount = computed(() => items.value.filter((item) => item.bogo).length);
const display = computed(() => snapshot.value?.settings.adDisplay ?? "cards");
const columns = computed(() => snapshot.value?.settings.adColumns ?? 2);
// Cards keep their width and pick up more columns as the window widens.
const cardGridStyle = computed(() => ({
  gridTemplateColumns: `repeat(auto-fill, minmax(min(100%, ${
    columns.value === 3 ? 250 : 340
  }px), 1fr))`,
}));

const filtered = computed(() => {
  const q = query.value.trim().toLowerCase();
  return items.value
    .filter((item) => {
      if (retailerFilter.value && item.retailer !== retailerFilter.value) {
        return false;
      }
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

function dates(item: BogoItem): string {
  if (!item.startLabel && !item.endLabel) return "";
  return `${item.startLabel} – ${item.endLabel}`;
}

function watchedIdFor(item: BogoItem): string | null {
  const ids = new Set(item.matchedWatchIds);
  return (
    snapshot.value?.watchlist.find(
      (watch) => watch.kind === "product" && ids.has(watch.id),
    )?.id ?? null
  );
}

async function toggleWatch(item: BogoItem) {
  if (watchPending.value) return;
  watchPending.value = item.id;
  try {
    const id = watchedIdFor(item);
    if (id) await removeWatch(id);
    else await addWatch(item.title, "product");
  } catch {
    /* toast already shown */
  } finally {
    watchPending.value = null;
  }
}

function openHistory(item: BogoItem) {
  void openItemHistory(item);
}
</script>

<template>
  <div class="px-4 py-5 sm:px-8 sm:py-7">
    <div class="flex flex-wrap items-start justify-between gap-4">
      <div>
        <p class="muted text-[11px] font-medium uppercase tracking-wider">
          {{
            ads.length
              ? `${ads.length} stores · ${ads[0].label}`
              : "All retailers"
          }}
        </p>
        <h1
          class="mt-1 text-[22px] font-semibold leading-tight tracking-tight sm:text-[28px]"
        >
          This week's ad
        </h1>
        <p class="muted mt-1 text-sm">
          <template v-if="ads.length">
            {{ adLabels }} · {{ items.length }} products ·
            {{ bogoCount }} buy-one-get-one
          </template>
          <template v-else> No offers yet — refresh to pull this week's offers. </template>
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

    <!-- Retailer filter -->
    <div
      v-if="retailerIds.length"
      class="mt-3 flex flex-wrap items-center gap-2"
      role="group"
      aria-label="Filter deals by retailer"
    >
      <button
        class="btn h-8 border px-3 text-xs"
        :class="
          retailerFilter === null
            ? 'border-transparent font-semibold'
            : 'border-[var(--border)] muted'
        "
        :style="
          retailerFilter === null
            ? { background: 'var(--accent-soft)', color: 'var(--accent)' }
            : undefined
        "
        :aria-pressed="retailerFilter === null"
        @click="retailerFilter = null"
      >
        All
      </button>
      <button
        v-for="id in retailerIds"
        :key="id"
        class="btn h-8 border px-3 text-xs"
        :class="
          retailerFilter === id
            ? 'border-transparent font-semibold'
            : 'border-[var(--border)] muted'
        "
        :style="
          retailerFilter === id
            ? { background: 'var(--accent-soft)', color: 'var(--accent)' }
            : undefined
        "
        :aria-pressed="retailerFilter === id"
        @click="retailerFilter = id"
      >
        {{ retailerName(id) }}
      </button>
    </div>

    <!-- Cards -->
    <div
      v-if="filtered.length && display === 'cards'"
      class="mt-4 grid gap-3"
      :style="cardGridStyle"
    >
      <ItemCard v-for="item in filtered" :key="item.id" :item="item" />
    </div>

    <!-- Table -->
    <div
      v-else-if="filtered.length && display === 'table'"
      class="card mt-4 overflow-x-auto"
    >
      <table class="w-full min-w-[620px] table-fixed border-collapse text-left text-sm">
        <thead>
          <tr class="muted text-[11px] font-medium uppercase tracking-wider">
            <th class="px-4 py-2.5 font-medium">Product</th>
            <th class="w-[132px] px-3 py-2.5 font-medium">Deal</th>
            <th class="w-[108px] px-3 py-2.5 font-medium">Dates</th>
            <th class="w-[96px] px-3 py-2.5 text-right font-medium">Actions</th>
          </tr>
        </thead>
        <tbody>
          <tr
            v-for="item in filtered"
            :key="item.id"
            class="cursor-pointer border-t border-[var(--border)] transition-colors hover:bg-[var(--hover)]"
            :title="`See the history of ${item.title}`"
            @click="openHistory(item)"
          >
            <td class="px-4 py-2.5">
              <div class="flex items-center gap-3">
                <div
                  class="grid h-11 w-11 shrink-0 place-items-center overflow-hidden rounded-md border border-[var(--border)] bg-[var(--shell)]"
                >
                  <img
                    v-if="item.imageUrl && !imageFailed.has(item.id)"
                    :src="imageSrc(item.imageUrl)"
                    :alt="item.title"
                    class="h-full w-full object-contain p-1"
                    loading="lazy"
                    @error="imageFailed.add(item.id)"
                  />
                  <ShoppingBag
                    v-else
                    :size="18"
                    class="muted"
                    :stroke-width="1.4"
                  />
                </div>
                <div class="min-w-0">
                  <p class="line-clamp-2 text-[13px] font-medium leading-snug">
                    {{ item.title }}
                  </p>
                  <p class="muted truncate text-[11px]">
                    {{
                      [item.brand, item.department].filter(Boolean).join(" · ") ||
                      item.description
                    }}
                  </p>
                </div>
              </div>
            </td>
            <td class="whitespace-nowrap px-3 py-2.5">
              <span
                class="chip"
                :style="
                  item.bogo
                    ? { background: 'var(--accent-soft)', color: 'var(--accent)' }
                    : { border: '1px solid var(--border)', fontWeight: 600 }
                "
              >
                {{ item.deal }}
              </span>
            </td>
            <td class="muted whitespace-nowrap px-3 py-2.5 text-xs">
              {{ dates(item) || "—" }}
            </td>
            <td class="px-3 py-2.5">
              <div class="flex items-center justify-end gap-1">
                <button
                  class="grid h-8 w-8 place-items-center rounded-md transition-colors hover:bg-[var(--hover)] disabled:opacity-50"
                  :class="
                    watchedIdFor(item)
                      ? ''
                      : 'text-[var(--muted)] hover:text-[var(--text)]'
                  "
                  :style="
                    watchedIdFor(item)
                      ? { background: 'var(--accent-soft)', color: 'var(--accent)' }
                      : undefined
                  "
                  :disabled="watchPending === item.id"
                  :title="
                    watchedIdFor(item)
                      ? `Stop watching ${item.title}`
                      : `Watch ${item.title} every week`
                  "
                  :aria-pressed="!!watchedIdFor(item)"
                  @click.stop="toggleWatch(item)"
                >
                  <BookmarkCheck v-if="watchedIdFor(item)" :size="14" />
                  <BookmarkPlus v-else :size="14" />
                </button>
                <button
                  class="grid h-8 w-8 place-items-center rounded-md text-[var(--muted)] transition-colors hover:bg-[var(--hover)] hover:text-[var(--text)]"
                  title="Open the Publix weekly ad"
                  @click.stop="openUrl('https://www.publix.com/savings/weekly-ad')"
                >
                  <ExternalLink :size="14" />
                </button>
              </div>
            </td>
          </tr>
        </tbody>
      </table>
    </div>

    <!-- List -->
    <div
      v-else-if="filtered.length && display === 'list'"
      class="mt-4 flex flex-col gap-2"
    >
      <article
        v-for="item in filtered"
        :key="item.id"
        class="card flex cursor-pointer items-center gap-3 p-3 transition-colors hover:border-[var(--muted)]"
        :class="item.matchedWatchIds.length ? 'ring-1' : ''"
        :style="
          item.matchedWatchIds.length
            ? { '--tw-ring-color': 'var(--accent)' }
            : undefined
        "
        tabindex="0"
        :title="`See the history of ${item.title}`"
        @click="openHistory(item)"
        @keydown.enter.self="openHistory(item)"
      >
        <div
          class="grid h-12 w-12 shrink-0 place-items-center overflow-hidden rounded-lg border border-[var(--border)] bg-[var(--shell)]"
        >
          <img
            v-if="item.imageUrl && !imageFailed.has(item.id)"
            :src="imageSrc(item.imageUrl)"
            :alt="item.title"
            class="h-full w-full object-contain p-1"
            loading="lazy"
            @error="imageFailed.add(item.id)"
          />
          <ShoppingBag v-else :size="20" class="muted" :stroke-width="1.4" />
        </div>

        <div class="min-w-0 flex-1">
          <div class="flex items-center gap-1.5">
            <span
              class="chip shrink-0"
              :style="
                item.bogo
                  ? { background: 'var(--accent-soft)', color: 'var(--accent)' }
                  : { border: '1px solid var(--border)', fontWeight: 600 }
              "
            >
              {{ item.deal }}
            </span>
            <span v-if="item.requiresCoupon" class="chip border border-[var(--border)] muted">
              Digital coupon
            </span>
          </div>
          <p class="mt-1 truncate text-[13px] font-medium">{{ item.title }}</p>
          <p class="muted truncate text-[11px]">
            {{ [item.brand, item.department, dates(item)].filter(Boolean).join(" · ") }}
          </p>
        </div>

        <div class="flex shrink-0 items-center gap-1">
          <button
            class="grid h-9 w-9 place-items-center rounded-md transition-colors hover:bg-[var(--hover)] disabled:opacity-50"
            :class="
              watchedIdFor(item)
                ? ''
                : 'text-[var(--muted)] hover:text-[var(--text)]'
            "
            :style="
              watchedIdFor(item)
                ? { background: 'var(--accent-soft)', color: 'var(--accent)' }
                : undefined
            "
            :disabled="watchPending === item.id"
            :title="
              watchedIdFor(item)
                ? `Stop watching ${item.title}`
                : `Watch ${item.title} every week`
            "
            :aria-pressed="!!watchedIdFor(item)"
            @click.stop="toggleWatch(item)"
          >
            <BookmarkCheck v-if="watchedIdFor(item)" :size="15" />
            <BookmarkPlus v-else :size="15" />
          </button>
          <button
            class="grid h-9 w-9 place-items-center rounded-md text-[var(--muted)] transition-colors hover:bg-[var(--hover)] hover:text-[var(--text)]"
            title="Open the Publix weekly ad"
            @click.stop="openUrl('https://www.publix.com/savings/weekly-ad')"
          >
            <ExternalLink :size="15" />
          </button>
        </div>
      </article>
    </div>

    <div
      v-else-if="!filtered.length"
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
