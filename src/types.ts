export type ThemeMode = "system" | "light" | "dark";
export type Tab = "specials" | "matches" | "watchlist" | "settings";

export interface Settings {
  storeNumber: string;
  checkIntervalHours: number;
  notificationsEnabled: boolean;
  closeToTray: boolean;
  autoCheck: boolean;
  theme: ThemeMode;
  accent: string;
  fontFamily: string;
  fontSize: number;
  zoom: number;
}

export interface BogoItem {
  id: string;
  title: string;
  brand: string;
  deal: string;
  description: string;
  additionalInfo: string;
  startDate: string;
  endDate: string;
  startLabel: string;
  endLabel: string;
  imageUrl: string;
  department: string;
  categories: string[];
  sneakPeek: boolean;
  requiresCoupon: boolean;
  bogo: boolean;
  matchedWatchIds: string[];
  matchedWatchNames: string[];
}

export interface WatchItem {
  id: string;
  name: string;
  tokens: string[];
  createdAt: string;
}

export interface AdInfo {
  label: string;
  startDate: string;
  endDate: string;
  storeNumber: string;
  fetchedAt: string;
  total: number;
}

export interface Snapshot {
  version: string;
  settings: Settings;
  watchlist: WatchItem[];
  items: BogoItem[];
  ad: AdInfo | null;
  lastChecked: string | null;
  lastCheckedLabel: string;
  error: string | null;
  refreshing: boolean;
  matches: number;
}
