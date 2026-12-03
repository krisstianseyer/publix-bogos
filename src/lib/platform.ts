import { ref } from "vue";

/** The Android build shares this frontend, so a few labels adapt to it. */
export const isAndroid =
  typeof navigator !== "undefined" && /Android/i.test(navigator.userAgent);

const query =
  typeof window !== "undefined"
    ? window.matchMedia("(max-width: 820px)")
    : undefined;

/** True when the window is phone-sized, which also covers the Android app. */
export const isPhone = ref(query?.matches ?? false);

if (query) {
  query.addEventListener("change", (event) => {
    isPhone.value = event.matches;
  });
}
