import type { SearchResult } from "../types";

// Client-side sorting for Search Trackers results (#111).

export type SearchSortKey = "name" | "source" | "size" | "seeders" | "date";
export type SortDirection = "asc" | "desc";
export interface SearchSort {
  key: SearchSortKey;
  direction: SortDirection;
}

// Matches the order the backend returns (it sorts by seeders, most first).
export const DEFAULT_SEARCH_SORT: SearchSort = { key: "seeders", direction: "desc" };

// Text columns start A→Z; numbers and dates start biggest / newest first.
const FIRST_DIRECTION: Record<SearchSortKey, SortDirection> = {
  name: "asc",
  source: "asc",
  size: "desc",
  seeders: "desc",
  date: "desc",
};

/** Sort after clicking a column header: same column flips direction, a new one starts at its natural direction. */
export function nextSearchSort(current: SearchSort, key: SearchSortKey): SearchSort {
  if (current.key === key) return { key, direction: current.direction === "asc" ? "desc" : "asc" };
  return { key, direction: FIRST_DIRECTION[key] };
}

/**
 * Parses a result date to epoch ms, or null when it is empty or unreadable. Scrapers mostly
 * normalize to YYYY-MM-DD, but Torznab/Jackett pass an unparseable pubDate through raw.
 */
export function parseResultDate(date: string): number | null {
  const s = date.trim();
  if (!s) return null;
  const ymd = /^(\d{4})-(\d{2})-(\d{2})$/.exec(s);
  if (ymd) return Date.UTC(Number(ymd[1]), Number(ymd[2]) - 1, Number(ymd[3]));
  const t = Date.parse(s);
  return Number.isNaN(t) ? null : t;
}

const collator = new Intl.Collator(undefined, { numeric: true, sensitivity: "base" });

/** Returns a new, sorted array; results with no date always sort last. Ties keep their incoming order. */
export function sortSearchResults(results: SearchResult[], sort: SearchSort): SearchResult[] {
  const sign = sort.direction === "asc" ? 1 : -1;
  const dates = sort.key === "date" ? new Map(results.map((r) => [r, parseResultDate(r.date)])) : null;
  return results
    .map((r, i) => ({ r, i }))
    .sort((a, b) => {
      let cmp = 0;
      switch (sort.key) {
        case "name":
          cmp = collator.compare(a.r.title, b.r.title);
          break;
        case "source":
          cmp = collator.compare(a.r.source, b.r.source);
          break;
        case "size":
          cmp = a.r.size_bytes - b.r.size_bytes;
          break;
        case "seeders":
          cmp = a.r.seeders - b.r.seeders;
          break;
        case "date": {
          const da = dates!.get(a.r) ?? null;
          const db = dates!.get(b.r) ?? null;
          if (da === null || db === null) {
            if (da !== db) return da === null ? 1 : -1;
            break;
          }
          cmp = da - db;
          break;
        }
      }
      return cmp !== 0 ? cmp * sign : a.i - b.i;
    })
    .map(({ r }) => r);
}
