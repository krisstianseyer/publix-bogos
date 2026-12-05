<script setup lang="ts">
import { computed, ref } from "vue";
import { ArrowLeft, CalendarClock, ShoppingBag } from "@lucide/vue";
import { imageSrc, snapshot } from "../store";
import type { ProductHistory } from "../types";

const props = defineProps<{ product: ProductHistory }>();
const emit = defineEmits<{ close: [] }>();

const failed = ref(false);
const imageUrl = computed(() => props.product.imageUrl);
const weeks = computed(() => props.product.weeks);
const bogoWeeks = computed(() => weeks.value.filter((week) => week.bogo).length);
const firstSeen = computed(
  () => weeks.value[weeks.value.length - 1]?.label ?? "This week",
);
const bestAmount = computed(() => {
  const saving = props.product.bestSaving;
  if (!saving) return "—";
  const amount = saving.match(/\$[\d.,]+/);
  return amount ? amount[0] : saving;
});
const meta = computed(() =>
  [props.product.brand, props.product.department].filter(Boolean).join(" · "),
);
</script>

<template>
  <div class="px-4 py-5 sm:px-8 sm:py-7">
    <button class="btn btn-outline h-9 px-3 text-xs" @click="emit('close')">
      <ArrowLeft :size="15" />
      Back
    </button>

    <p class="muted mt-4 text-[11px] font-medium uppercase tracking-wider">
      Product history · Store {{ snapshot?.settings.storeNumber }}
    </p>
    <h1
      class="mt-1 text-[22px] font-semibold leading-tight tracking-tight sm:text-[28px]"
    >
      {{ product.title }}
    </h1>
    <p class="muted mt-1 flex flex-wrap items-center gap-2 text-sm">
      <span v-if="meta">{{ meta }}</span>
      <span
        v-if="!product.inCurrent"
        class="chip border border-[var(--border)] muted"
      >
        Not in this week's ad
      </span>
    </p>

    <div class="card mt-5 flex flex-col gap-4 p-4 sm:flex-row sm:items-center">
      <div
        class="grid h-[84px] w-[84px] shrink-0 place-items-center overflow-hidden rounded-lg border border-[var(--border)] bg-[var(--shell)]"
      >
        <img
          v-if="imageUrl && !failed"
          :src="imageSrc(imageUrl)"
          :alt="product.title"
          class="h-full w-full object-contain p-1.5"
          @error="failed = true"
        />
        <ShoppingBag v-else :size="26" class="muted" :stroke-width="1.4" />
      </div>
      <div class="grid flex-1 grid-cols-2 gap-3 sm:grid-cols-4">
        <div>
          <p class="muted text-[10px] font-medium uppercase tracking-wider">
            Weeks seen
          </p>
          <p class="mt-0.5 text-[19px] font-semibold leading-tight">
            {{ product.weeksSeen }}
          </p>
        </div>
        <div>
          <p class="muted text-[10px] font-medium uppercase tracking-wider">
            BOGO weeks
          </p>
          <p class="mt-0.5 text-[19px] font-semibold leading-tight">
            {{ bogoWeeks }}
          </p>
        </div>
        <div>
          <p class="muted text-[10px] font-medium uppercase tracking-wider">
            Best saving
          </p>
          <p class="mt-0.5 truncate text-[15px] font-semibold leading-tight">
            {{ bestAmount }}
          </p>
        </div>
        <div>
          <p class="muted text-[10px] font-medium uppercase tracking-wider">
            First seen
          </p>
          <p class="mt-0.5 truncate text-[15px] font-medium leading-tight">
            {{ firstSeen }}
          </p>
        </div>
      </div>
    </div>

    <h2 class="mt-7 flex items-center gap-2 text-[15px] font-semibold">
      <CalendarClock :size="16" class="muted" />
      Every week
    </h2>

    <div v-if="weeks.length" class="mt-2 flex flex-col gap-2">
      <div
        v-for="(week, index) in weeks"
        :key="week.endDate"
        class="card flex flex-wrap items-center justify-between gap-2 px-4 py-3"
      >
        <div class="min-w-0">
          <div class="flex flex-wrap items-center gap-1.5">
            <p class="truncate text-sm font-medium">{{ week.label }}</p>
            <span
              v-if="index === 0"
              class="chip border border-[var(--border)] muted"
            >
              Latest
            </span>
            <span v-if="week.bogo" class="chip border border-[var(--border)]">
              BOGO
            </span>
          </div>
          <p class="muted mt-0.5 truncate text-xs">{{ week.deal }}</p>
        </div>
        <span v-if="week.saving" class="muted shrink-0 text-xs">
          {{ week.saving }}
        </span>
      </div>
    </div>
    <p v-else class="card muted mt-2 px-4 py-3 text-xs">
      This product has not been saved in an ad week yet.
    </p>
  </div>
</template>
