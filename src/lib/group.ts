import type { BogoItem, WatchItem } from "../types";

export interface WatchGroup {
  watch: WatchItem;
  items: BogoItem[];
}

/** Group ad items by the watchlist entry they match. Keep order of the watchlist. */
export function groupMatches(
  watchlist: WatchItem[],
  items: BogoItem[],
): WatchGroup[] {
  return watchlist.map((watch) => ({
    watch,
    items: items.filter((item) => item.matchedWatchIds.includes(watch.id)),
  }));
}

export function totalMatches(groups: WatchGroup[]): number {
  return groups.reduce((sum, group) => sum + group.items.length, 0);
}
