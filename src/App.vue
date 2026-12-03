<script setup lang="ts">
import { onMounted, onBeforeUnmount, watch } from "vue";
import TitleBar from "./components/TitleBar.vue";
import SideNav from "./components/SideNav.vue";
import PhoneHeader from "./components/PhoneHeader.vue";
import PhoneNav from "./components/PhoneNav.vue";
import SpecialsView from "./views/SpecialsView.vue";
import MatchesView from "./views/MatchesView.vue";
import WatchlistView from "./views/WatchlistView.vue";
import SettingsView from "./views/SettingsView.vue";
import AboutModal from "./components/AboutModal.vue";
import {
  snapshot,
  booted,
  tab,
  aboutOpen,
  toast,
  init,
  saveSettings,
} from "./store";
import { isPhone } from "./lib/platform";
import { applyAppearance } from "./theme";

const systemDark = window.matchMedia("(prefers-color-scheme: dark)");

function applyCurrentTheme() {
  if (snapshot.value) applyAppearance(snapshot.value.settings);
}

watch(
  () => snapshot.value?.settings,
  () => applyCurrentTheme(),
  { deep: true },
);

systemDark.addEventListener("change", applyCurrentTheme);

function onWheel(event: WheelEvent) {
  if (!event.ctrlKey || !snapshot.value) return;
  event.preventDefault();
  const current = snapshot.value.settings;
  const step = event.deltaY < 0 ? 0.05 : -0.05;
  const zoom = Math.round(Math.min(1.6, Math.max(0.7, current.zoom + step)) * 100) / 100;
  if (zoom === current.zoom) return;
  const next = { ...snapshot.value, settings: { ...current, zoom } };
  snapshot.value = next;
  applyAppearance(next.settings);
  saveSettings(next.settings);
}

onMounted(async () => {
  await init();
  applyCurrentTheme();
  window.addEventListener("wheel", onWheel, { passive: false });
});

onBeforeUnmount(() => {
  systemDark.removeEventListener("change", applyCurrentTheme);
  window.removeEventListener("wheel", onWheel);
});
</script>

<template>
  <div class="flex h-full flex-col overflow-hidden bg-[var(--shell)] text-[var(--text)]">
    <PhoneHeader v-if="isPhone" />
    <TitleBar v-else />
    <div
      class="flex min-h-0 flex-1"
      :class="isPhone ? '' : 'gap-2 px-2 pb-2'"
    >
      <SideNav v-if="!isPhone" />
      <main
        class="min-w-0 flex-1 overflow-y-auto"
        :class="isPhone ? '' : 'card rounded-2xl'"
      >
        <div v-if="!booted" class="grid h-full place-items-center">
          <span class="muted text-sm">Loading…</span>
        </div>
        <template v-else>
          <SpecialsView v-if="tab === 'specials'" />
          <MatchesView v-else-if="tab === 'matches'" />
          <WatchlistView v-else-if="tab === 'watchlist'" />
          <SettingsView v-else />
        </template>
      </main>
    </div>
    <PhoneNav v-if="isPhone" />

    <AboutModal v-if="aboutOpen" @close="aboutOpen = false" />

    <transition
      enter-active-class="transition duration-150"
      enter-from-class="opacity-0 translate-y-2"
      leave-active-class="transition duration-150"
      leave-to-class="opacity-0"
    >
      <button
        v-if="toast"
        class="fixed z-50 max-w-sm rounded-xl border border-[var(--border)] bg-[var(--panel)] px-4 py-3 text-left text-sm shadow-lg"
        :class="isPhone ? 'bottom-24 left-3 right-3' : 'bottom-5 right-5'"
        @click="toast = ''"
      >
        {{ toast }}
      </button>
    </transition>
  </div>
</template>
