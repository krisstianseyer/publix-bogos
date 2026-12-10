<script setup lang="ts">
import { computed } from "vue";
import { Sparkles } from "@lucide/vue";
import ItemCard from "../components/ItemCard.vue";
import { goTab, snapshot } from "../store";
import { groupMatches, totalMatches } from "../lib/group";

const groups = computed(() => {
  const current = snapshot.value;
  if (!current) return [];
  return groupMatches(current.watchlist, current.items);
});

const matchTotal = computed(() => totalMatches(groups.value));
</script>

<template>
  <div class="px-4 py-5 sm:px-8 sm:py-7">
    <p class="muted text-[11px] font-medium uppercase tracking-wider">
      Watchlist alerts
    </p>
    <h1
      class="mt-1 text-[22px] font-semibold leading-tight tracking-tight sm:text-[28px]"
    >
      Watch matches
    </h1>
    <p class="muted mt-1 text-sm">
      {{ matchTotal }} weekly ad
      {{ matchTotal === 1 ? "product matches" : "products match" }} your
      watchlist this ad week.
    </p>

    <div
      v-if="!snapshot?.watchlist.length"
      class="mt-12 flex flex-col items-center justify-center gap-3 py-14 text-center"
    >
      <Sparkles :size="40" :stroke-width="1.2" class="muted" />
      <p class="muted max-w-sm text-sm">
        Your watchlist is empty. Add products you buy often and this view fills
        up whenever they appear in the Publix weekly ad.
      </p>
      <button
        class="btn btn-outline h-9 px-4 text-xs"
        @click="goTab('watchlist')"
      >
        Build my watchlist
      </button>
    </div>

    <div v-else class="mt-6 flex flex-col gap-7">
      <section v-for="group in groups" :key="group.watch.id">
        <div class="mb-2 flex items-center justify-between gap-3">
          <div class="flex min-w-0 items-center gap-2">
            <h2 class="truncate text-[15px] font-semibold">
              {{ group.watch.name }}
            </h2>
            <span
              v-if="group.items.length"
              class="chip"
              :style="{
                background: 'var(--accent-soft)',
                color: 'var(--accent)',
              }"
            >
              {{ group.items.length }} in ad
            </span>
          </div>
          <span v-if="!group.items.length" class="muted text-xs">
            Not in this week's ad
          </span>
        </div>

        <div
          v-if="group.items.length"
          class="grid grid-cols-1 gap-3 lg:grid-cols-2"
        >
          <ItemCard
            v-for="item in group.items"
            :key="item.id"
            :item="item"
            show-retailer
          />
        </div>
        <div v-else class="card muted px-4 py-3 text-xs">
          We'll alert you the next time “{{ group.watch.name }}” appears in the
          weekly ad.
        </div>
      </section>
    </div>
  </div>
</template>
