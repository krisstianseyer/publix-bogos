import type { Settings } from "./types";

export function isDark(settings: Settings): boolean {
  if (settings.theme === "dark") return true;
  if (settings.theme === "light") return false;
  return window.matchMedia("(prefers-color-scheme: dark)").matches;
}

function luminance(hex: string): number {
  const clean = hex.replace("#", "");
  const full =
    clean.length === 3
      ? clean
          .split("")
          .map((c) => c + c)
          .join("")
      : clean;
  const r = parseInt(full.slice(0, 2), 16) / 255;
  const g = parseInt(full.slice(2, 4), 16) / 255;
  const b = parseInt(full.slice(4, 6), 16) / 255;
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

function rgba(hex: string, alpha: number): string {
  const clean = hex.replace("#", "");
  const full =
    clean.length === 3
      ? clean
          .split("")
          .map((c) => c + c)
          .join("")
      : clean;
  const r = parseInt(full.slice(0, 2), 16);
  const g = parseInt(full.slice(2, 4), 16);
  const b = parseInt(full.slice(4, 6), 16);
  return `rgba(${r}, ${g}, ${b}, ${alpha})`;
}

export function applyAppearance(settings: Settings) {
  const root = document.documentElement;
  const dark = isDark(settings);
  root.classList.toggle("dark", dark);

  const accent =
    settings.accent === "auto" ? (dark ? "#ecedef" : "#111827") : settings.accent;
  root.style.setProperty("--accent", accent);
  root.style.setProperty(
    "--accent-contrast",
    luminance(accent) > 0.62 ? "#111111" : "#ffffff",
  );
  root.style.setProperty("--accent-soft", rgba(accent, dark ? 0.16 : 0.1));
  root.style.setProperty("--app-font", settings.fontFamily);
  // Tailwind sizes are rem-based, so scale the root to honor the font setting.
  root.style.fontSize = `${(settings.fontSize / 14) * 16}px`;
  root.style.setProperty("zoom", String(settings.zoom));
}
