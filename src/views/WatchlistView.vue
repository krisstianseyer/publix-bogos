<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import {
  Bookmark,
  BookmarkCheck,
  ClipboardList,
  Plus,
  Trash2,
} from "@lucide/vue";
import {
  addWatch,
  history,
  imageSrc,
  loadHistory,
  removeWatch,
  snapshot,
} from "../store";
import { productKey } from "../lib/tokens";

const name = ref("");
const submitting = ref(false);
const imageFailed = ref(new Set<string>());

onMounted(loadHistory);
watch(() => snapshot.value?.lastChecked, loadHistory);
watch(() => snapshot.value?.settings.storeNumber, loadHistory);
// A different set of retailers also means a different archive.
watch(() => snapshot.value?.ads.length, loadHistory);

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

/** Image for each watch: this week's matching card, else the saved archive. */
const watchImages = computed(() => {
  const images = new Map<string, string>();
  const items = snapshot.value?.items ?? [];
  const archive = history.value ?? [];
  for (const watch of snapshot.value?.watchlist ?? []) {
    const current = items.find(
      (item) => item.imageUrl && item.matchedWatchIds.includes(watch.id),
    );
    const archived = archive.find(
      (product) => product.imageUrl && product.key === productKey(watch.name),
    );
    const url = current?.imageUrl || archived?.imageUrl;
    if (url) images.set(watch.id, url);
  }
  return images;
});

function imageFor(id: string): string {
  return imageSrc(watchImages.value.get(id) ?? "");
}

function imageError(id: string) {
  imageFailed.value.add(id);
}

// Cards keep their width and pick up more columns as the window widens.
const cardGridStyle = computed(() => ({
  gridTemplateColumns: `repeat(auto-fill, minmax(min(100%, ${
    snapshot.value?.settings.adColumns === 3 ? 250 : 340
  }px), 1fr))`,
}));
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

    <div v-else class="mt-6 grid gap-3" :style="cardGridStyle">
      <article
        v-for="watch in snapshot.watchlist"
        :key="watch.id"
        class="card flex gap-3 p-3 sm:p-4"
      >
        <div
          class="grid h-[60px] w-[60px] shrink-0 place-items-center overflow-hidden rounded-lg border border-[var(--border)] bg-[var(--shell)]"
          :style="
            !watchImages.has(watch.id) && matchCounts.get(watch.id)
              ? {
                  background: 'var(--accent-soft)',
                  borderColor: 'transparent',
                  color: 'var(--accent)',
                }
              : undefined
          "
        >
          <img
            v-if="watchImages.has(watch.id) && !imageFailed.has(watch.id)"
            :src="imageFor(watch.id)"
            :alt="watch.name"
            class="h-full w-full object-contain p-1"
            loading="lazy"
            @error="imageError(watch.id)"
          />
          <BookmarkCheck
            v-else-if="matchCounts.get(watch.id)"
            :size="24"
            :stroke-width="1.6"
          />
          <Bookmark v-else :size="24" :stroke-width="1.6" class="muted" />
        </div>

        <div class="flex min-w-0 flex-1 flex-col">
          <div class="flex items-start justify-between gap-2">
            <div class="min-w-0">
              <span class="chip border border-[var(--border)] muted">
                {{ watch.kind === "product" ? "Exact product" : "Any match" }}
              </span>
              <h3
                class="mt-1.5 truncate text-[14px] font-semibold leading-snug sm:text-[15px]"
                :title="watch.name"
              >
                {{ watch.name }}
              </h3>
            </div>
            <button
              class="grid h-8 w-8 shrink-0 place-items-center rounded-md text-[var(--muted)] transition-colors hover:bg-[var(--hover)] hover:text-red-400"
              title="Remove from watchlist"
              @click="removeWatch(watch.id)"
            >
              <Trash2 :size="15" />
            </button>
          </div>

          <div class="mt-1.5">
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
            <span v-else class="muted text-[11px]">
              Not in this week's ad
            </span>
          </div>

          <div class="mt-auto flex flex-wrap gap-1 pt-2.5">
            <span
              v-for="token in watch.tokens"
              :key="token"
              class="rounded border border-[var(--border)] px-1.5 py-0.5 text-[10px] text-[var(--muted)]"
            >
              {{ token }}
            </span>
          </div>
        </div>
      </article>
    </div>
  </div>
</template>
