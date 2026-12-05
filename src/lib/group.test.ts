import { describe, expect, it } from "vitest";
import { groupMatches, totalMatches } from "./group";
import type { BogoItem, WatchItem } from "../types";

const watch = (id: string, name: string): WatchItem => ({
  id,
  name,
  kind: "keywords",
  tokens: [name.toLowerCase()],
  createdAt: "",
});

const item = (id: string, matched: string[]): BogoItem =>
  ({
    id,
    title: id,
    matchedWatchIds: matched,
  }) as BogoItem;

describe("groupMatches", () => {
  it("keeps watchlist order and attaches only matching items", () => {
    const groups = groupMatches(
      [watch("w1", "Coffee"), watch("w2", "Ice Cream")],
      [item("a", ["w2"]), item("b", []), item("c", ["w1", "w2"])],
    );
    expect(groups.map((g) => g.watch.id)).toEqual(["w1", "w2"]);
    expect(groups[0].items.map((i) => i.id)).toEqual(["c"]);
    expect(groups[1].items.map((i) => i.id)).toEqual(["a", "c"]);
  });

  it("returns an entry for every watch even without matches", () => {
    const groups = groupMatches([watch("w1", "Coffee")], []);
    expect(groups).toHaveLength(1);
    expect(groups[0].items).toEqual([]);
  });

  it("counts matches across groups", () => {
    const groups = groupMatches(
      [watch("w1", "Coffee"), watch("w2", "Tea")],
      [item("a", ["w1"]), item("b", ["w1", "w2"])],
    );
    expect(totalMatches(groups)).toBe(3);
  });
});
