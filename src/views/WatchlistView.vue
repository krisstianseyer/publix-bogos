<script setup lang="ts">
import { computed, ref } from "vue";
import { ClipboardList, Plus, Trash2 } from "@lucide/vue";
import { addWatch, removeWatch, snapshot } from "../store";

const name = ref("");
const submitting = ref(false);

async function submit() {
  const value = name.value.trim();
  if (!value || submitting.value) return;
  submitting.value = true;
  try {
    await addWatch(value);
    name.value = "";
  } catch {
    /* toast already shown */
  } finally {
    submitting.value = false;
  }
}

const matchCounts = computed(() => {
  const counts = new Map<string, number>();
  for (const item of snapshot.value?.items ?? []) {
    for (const id of item.matchedWatchIds) {
      counts.set(id, (counts.get(id) ?? 0) + 1);
    }
  }
  return counts;
});
</script>

<template>
  <div class="px-4 py-5 sm:px-8 sm:py-7">
    <p class="muted text-[11px] font-medium uppercase tracking-wider">
      Your products
    </p>
    <h1
      class="mt-1 text-[22px] font-semibold leading-tight tracking-tight sm:text-[28px]"
    >
      Watchlist
    </h1>
    <p class="muted mt-1 text-sm">
      Bookmark a product on any ad card to follow that exact product. Type a
      product or brand here instead and every ad item containing all those words
      matches. Entries stay watched until you remove them.
    </p>

    <form class="mt-6 flex gap-2" @submit.prevent="submit">
      <input
        v-model="name"
        class="input h-10"
        placeholder="e.g. Ben & Jerry's, Vlasic pickles, Viva paper towels"
        maxlength="80"
      />
      <button
        class="btn btn-primary h-10 shrink-0 px-4"
        type="submit"
        :disabled="!name.trim() || submitting"
      >
        <Plus :size="16" />
        Add
      </button>
    </form>

    <p class="muted mt-2 text-xs">
      We ignore case, punctuation, plurals and filler words like “the” or
      “with”. “Coca-Cola” matches “Coca-Cola Zero Sugar”.
    </p>

    <div
      v-if="!snapshot?.watchlist.length"
      class="mt-12 flex flex-col items-center justify-center gap-3 py-14 text-center"
    >
      <ClipboardList :size="40" :stroke-width="1.2" class="muted" />
      <p class="muted max-w-sm text-sm">
        Nothing on the watchlist yet. Bookmark products on any weekly ad card
        and the app tells you whenever they are in the ad.
      </p>
    </div>

    <div v-else class="mt-6 flex flex-col gap-2">
      <div
        v-for="watch in snapshot.watchlist"
        :key="watch.id"
        class="card flex items-center gap-3 px-4 py-3"
      >
        <div class="min-w-0 flex-1">
          <div class="flex flex-wrap items-center gap-2">
            <span class="truncate text-sm font-medium">{{ watch.name }}</span>
            <span class="chip border border-[var(--border)] muted">
              {{ watch.kind === "product" ? "Exact product" : "Any match" }}
            </span>
            <span
              v-if="matchCounts.get(watch.id)"
              class="chip"
              :style="{
                background: 'var(--accent-soft)',
                color: 'var(--accent)',
              }"
            >
              {{ matchCounts.get(watch.id) }} in ad now
            </span>
            <span v-else class="muted text-[11px]">Not in this week's ad</span>
          </div>
          <div class="mt-1 flex flex-wrap gap-1">
            <span
              v-for="token in watch.tokens"
              :key="token"
              class="rounded border border-[var(--border)] px-1.5 py-0.5 text-[10px] text-[var(--muted)]"
            >
              {{ token }}
            </span>
          </div>
        </div>
        <button
          class="grid h-8 w-8 shrink-0 place-items-center rounded-md text-[var(--muted)] transition-colors hover:bg-[var(--hover)] hover:text-red-400"
          title="Remove from watchlist"
          @click="removeWatch(watch.id)"
        >
          <Trash2 :size="15" />
        </button>
      </div>
    </div>
  </div>
</template>
