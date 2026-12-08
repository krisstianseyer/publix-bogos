export type ThemeMode = "system" | "light" | "dark";
export type Tab = "specials" | "matches" | "watchlist" | "history" | "settings";
export type PurgeMode = "never" | "count" | "days";
export type AdDisplay = "cards" | "table" | "list";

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
  purgeMode: PurgeMode;
  purgeKeepAds: number;
  purgeAfterDays: number;
  autoUpdate: boolean;
  updateIntervalHours: number;
  adDisplay: AdDisplay;
  adColumns: 2 | 3;
  /** Optional Scavio key; when set, ads come from Scavio instead of Publix. */
  scavioApiKey: string;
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
  /** "product" follows one exact ad card; "keywords" matches any ad item. */
  kind: "product" | "keywords";
  tokens: string[];
  createdAt: string;
}

export interface ProductWeek {
  label: string;
  endDate: string;
  deal: string;
  saving: string;
  bogo: boolean;
}

export interface ProductHistory {
  key: string;
  title: string;
  brand: string;
  department: string;
  imageUrl: string;
  weeksSeen: number;
  inCurrent: boolean;
  currentDeal: string;
  currentSaving: string;
  bestSaving: string | null;
  weeks: ProductWeek[];
}

export interface AdInfo {
  label: string;
  startDate: string;
  endDate: string;
  storeNumber: string;
  fetchedAt: string;
  total: number;
}

export interface AdSummary {
  id: string;
  label: string;
  storeNumber: string;
  endDate: string;
  fetchedAt: string;
  total: number;
  bytes: number;
  current: boolean;
}

export interface AdsInfo {
  count: number;
  totalBytes: number;
  filePath: string;
  ads: AdSummary[];
}

export interface Snapshot {
  version: string;
  imageBase: string;
  settings: Settings;
  watchlist: WatchItem[];
  items: BogoItem[];
  ad: AdInfo | null;
  lastChecked: string | null;
  lastCheckedLabel: string;
  error: string | null;
  refreshing: boolean;
  matches: number;
  db: DbInfo;
}

export interface DbInfo {
  mode: "local";
  url: string;
  connected: boolean;
  error: string | null;
}

export interface StoreResult {
  storeNumber: string;
  name: string;
  street: string;
  city: string;
  state: string;
  zip: string;
  distance: number | null;
}

export interface UpdateInfo {
  current: string;
  latest: string;
  available: boolean;
  url: string;
  notes: string;
}
