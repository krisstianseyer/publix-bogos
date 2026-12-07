<script setup lang="ts">
import { onMounted, ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import { openUrl } from "@tauri-apps/plugin-opener";
import { notify } from "../store";

interface AccountStatus {
  signedIn: boolean;
  username: string;
  plan: string;
  verified: boolean;
  apiUrl: string;
  error: string | null;
}

const status = ref<AccountStatus | null>(null);
const username = ref("");
const password = ref("");
const busy = ref(false);
const message = ref<string | null>(null);
const error = ref<string | null>(null);

async function refreshStatus() {
  status.value = await invoke<AccountStatus>("account_status");
}

onMounted(refreshStatus);

async function signIn() {
  busy.value = true;
  error.value = null;
  message.value = null;
  try {
    status.value = await invoke<AccountStatus>("account_login", {
      username: username.value,
      password: password.value,
    });
    password.value = "";
    if (status.value.signedIn) {
      notify(
        status.value.plan === "pro"
          ? `Signed in as ${status.value.username} — Pro`
          : `Signed in as ${status.value.username}`,
      );
      if (status.value.error) message.value = status.value.error;
    }
  } catch (e) {
    error.value = String(e);
  } finally {
    busy.value = false;
  }
}

async function refreshPlan() {
  busy.value = true;
  error.value = null;
  try {
    status.value = await invoke<AccountStatus>("account_refresh");
    if (status.value.error) message.value = status.value.error;
    else message.value = status.value.plan === "pro" ? "Pro is active." : "No active subscription.";
  } catch (e) {
    error.value = String(e);
  } finally {
    busy.value = false;
  }
}

async function syncNow() {
  busy.value = true;
  error.value = null;
  try {
    await invoke("account_sync");
    notify("Watchlist synced");
  } catch (e) {
    error.value = String(e);
  } finally {
    busy.value = false;
  }
}

async function signOut() {
  busy.value = true;
  error.value = null;
  try {
    status.value = await invoke<AccountStatus>("account_logout");
    message.value = "Signed out. Your watchlist stays on this device.";
  } catch (e) {
    error.value = String(e);
  } finally {
    busy.value = false;
  }
}

function openWeb(path: string) {
  const base = status.value?.apiUrl ?? "";
  if (base) void openUrl(`${base}${path}`);
}
</script>

<template>
  <div class="flex flex-col gap-2">
    <p class="muted text-[11px] font-medium uppercase tracking-wider">Account</p>

    <template v-if="!status?.signedIn">
      <p class="muted text-xs">
        Sign in to sync your watchlist and get alerts. Without an account the app
        keeps {{ 10 }} watches on this device and stays quiet.
      </p>
      <form class="flex flex-col gap-2" @submit.prevent="signIn">
        <input
          v-model="username"
          class="field"
          placeholder="Username"
          autocomplete="username"
          :disabled="busy"
        />
        <input
          v-model="password"
          class="field"
          type="password"
          placeholder="Password"
          autocomplete="current-password"
          :disabled="busy"
        />
        <div class="flex gap-2">
          <button class="btn btn-primary h-9 flex-1" type="submit" :disabled="busy || !username || !password">
            {{ busy ? "Signing in…" : "Sign in" }}
          </button>
          <button class="btn h-9" type="button" :disabled="busy" @click="openWeb('/account')">
            Get Pro
          </button>
        </div>
      </form>
      <p class="muted text-xs">
        No account yet?
        <button class="underline" type="button" @click="openWeb('/register')">Create one</button>.
        Pro is $3/month or $25/year, with a 7-day trial.
      </p>
    </template>

    <template v-else>
      <div class="flex items-center justify-between gap-2">
        <div class="min-w-0">
          <p class="truncate text-sm font-medium">{{ status.username }}</p>
          <p class="muted text-xs">
            {{ status.plan === "pro" ? "Pro — synced watchlist and alerts" : "Free — this device only" }}
          </p>
        </div>
        <span
          class="rounded-md px-2 py-0.5 text-[11px] font-semibold uppercase tracking-wide"
          :style="
            status.plan === 'pro'
              ? { background: 'var(--accent)', color: 'var(--accent-fg, #fff)' }
              : { background: 'var(--hover)', color: 'var(--muted)' }
          "
        >
          {{ status.plan === "pro" ? "Pro" : "Free" }}
        </span>
      </div>

      <div class="flex flex-wrap gap-2">
        <button class="btn h-9 text-xs" :disabled="busy" @click="refreshPlan">Refresh plan</button>
        <button v-if="status.plan === 'pro'" class="btn h-9 text-xs" :disabled="busy" @click="syncNow">
          Sync now
        </button>
        <button class="btn h-9 text-xs" :disabled="busy" @click="openWeb('/account')">Manage billing</button>
        <button class="btn h-9 text-xs" :disabled="busy" @click="signOut">Sign out</button>
      </div>

      <p v-if="!status.verified" class="muted text-xs">
        Verify your email on the website before subscribing — receipts and alerts go there.
      </p>
    </template>

    <p v-if="message" class="muted text-xs">{{ message }}</p>
    <p v-if="error" class="text-xs" style="color: #c0392b">{{ error }}</p>
    <p v-if="status && !status.signedIn" class="muted text-[10px]">Service: {{ status.apiUrl }}</p>
  </div>
</template>
