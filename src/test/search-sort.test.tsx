import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { MemoryRouter } from "react-router-dom";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { SearchResult } from "../types";
import { DEFAULT_SEARCH_SORT, nextSearchSort, parseResultDate, sortSearchResults } from "../lib/searchSort";

// Issue #111: Search Trackers results can be sorted by name, source, size, seeders and date.

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn().mockResolvedValue(null) }));
const { searchTorrents, addMagnet } = vi.hoisted(() => ({ searchTorrents: vi.fn(), addMagnet: vi.fn() }));
vi.mock("../api/search", () => ({
  searchTorrents: (...a: unknown[]) => searchTorrents(...a),
  checkCacheAvailability: vi.fn().mockResolvedValue([]),
  getTrackerConfigs: vi.fn().mockResolvedValue([{ id: "p", name: "Prowlarr", url: "x", tracker_type: "prowlarr", enabled: true }]),
}));
vi.mock("../api/torrents", () => ({
  listTorrents: vi.fn().mockResolvedValue([]),
  addMagnet: (...a: unknown[]) => addMagnet(...a),
  selectTorrentFiles: vi.fn().mockResolvedValue(undefined),
}));

import SearchPage from "../pages/SearchPage";
import { TooltipProvider } from "../components/ui";

function r(title: string, source: string, size_bytes: number, seeders: number, date: string): SearchResult {
  const hash = title.toLowerCase().replace(/\W/g, "");
  return { title, magnet: `magnet:?xt=urn:btih:${hash}`, info_hash: hash, size_bytes, size_display: `${size_bytes} B`, seeders, leechers: 0, date, source, category: "" };
}

// Backend order: seeders, most first.
const RESULTS = [
  r("Bravo", "TPB", 300, 50, "2024-03-01"),
  r("alpha", "Prowlarr", 100, 20, "2025-01-15"),
  r("Charlie", "Jackett", 200, 5, ""),
  r("Delta", "Aardvark", 50, 1, "Tue, 10 Dec 2024 08:00:00 +0000"),
];
const titles = (list: SearchResult[]) => list.map((x) => x.title);

describe("sortSearchResults (#111)", () => {
  it("defaults to seeders, most first (the backend order)", () => {
    expect(DEFAULT_SEARCH_SORT).toEqual({ key: "seeders", direction: "desc" });
    expect(titles(sortSearchResults(RESULTS, DEFAULT_SEARCH_SORT))).toEqual(["Bravo", "alpha", "Charlie", "Delta"]);
    expect(titles(sortSearchResults(RESULTS, { key: "seeders", direction: "asc" }))).toEqual(["Delta", "Charlie", "alpha", "Bravo"]);
  });

  it("sorts by name case-insensitively, both directions", () => {
    expect(titles(sortSearchResults(RESULTS, { key: "name", direction: "asc" }))).toEqual(["alpha", "Bravo", "Charlie", "Delta"]);
    expect(titles(sortSearchResults(RESULTS, { key: "name", direction: "desc" }))).toEqual(["Delta", "Charlie", "Bravo", "alpha"]);
  });

  it("sorts by source", () => {
    expect(titles(sortSearchResults(RESULTS, { key: "source", direction: "asc" }))).toEqual(["Delta", "Charlie", "alpha", "Bravo"]);
  });

  it("sorts by size in bytes, not the display string", () => {
    const list = [r("A", "x", 9, 0, ""), r("B", "x", 10_000_000_000, 0, ""), r("C", "x", 500, 0, "")];
    expect(titles(sortSearchResults(list, { key: "size", direction: "desc" }))).toEqual(["B", "C", "A"]);
    expect(titles(sortSearchResults(list, { key: "size", direction: "asc" }))).toEqual(["A", "C", "B"]);
  });

  it("sorts by date across formats, with missing dates last in both directions", () => {
    expect(titles(sortSearchResults(RESULTS, { key: "date", direction: "desc" }))).toEqual(["alpha", "Delta", "Bravo", "Charlie"]);
    expect(titles(sortSearchResults(RESULTS, { key: "date", direction: "asc" }))).toEqual(["Bravo", "Delta", "alpha", "Charlie"]);
  });

  it("does not mutate the input and keeps ties in incoming order", () => {
    const copy = [...RESULTS];
    const tied = [r("X", "s", 1, 3, ""), r("Y", "s", 1, 3, ""), r("Z", "s", 1, 3, "")];
    expect(titles(sortSearchResults(tied, { key: "seeders", direction: "desc" }))).toEqual(["X", "Y", "Z"]);
    sortSearchResults(RESULTS, { key: "name", direction: "asc" });
    expect(RESULTS).toEqual(copy);
  });

  it("parses YYYY-MM-DD and RFC 2822 dates, and rejects junk", () => {
    expect(parseResultDate("2024-03-01")).toBe(Date.UTC(2024, 2, 1));
    expect(parseResultDate("Tue, 10 Dec 2024 08:00:00 +0000")).toBe(Date.UTC(2024, 11, 10, 8));
    expect(parseResultDate("")).toBeNull();
    expect(parseResultDate("yesterday-ish")).toBeNull();
  });

  it("header clicks flip the active column and start new columns at their natural direction", () => {
    expect(nextSearchSort({ key: "seeders", direction: "desc" }, "seeders")).toEqual({ key: "seeders", direction: "asc" });
    expect(nextSearchSort({ key: "seeders", direction: "desc" }, "name")).toEqual({ key: "name", direction: "asc" });
    expect(nextSearchSort({ key: "name", direction: "asc" }, "source")).toEqual({ key: "source", direction: "asc" });
    expect(nextSearchSort({ key: "name", direction: "asc" }, "size")).toEqual({ key: "size", direction: "desc" });
    expect(nextSearchSort({ key: "name", direction: "asc" }, "date")).toEqual({ key: "date", direction: "desc" });
  });
});

describe("SearchPage sortable columns (#111)", () => {
  beforeEach(() => {
    searchTorrents.mockReset().mockResolvedValue({ results: RESULTS, tracker_status: [] });
    addMagnet.mockReset().mockResolvedValue({ id: "new" });
  });

  async function setup() {
    render(<MemoryRouter><TooltipProvider><SearchPage /></TooltipProvider></MemoryRouter>);
    const input = screen.getByRole("textbox", { name: "Search torrents or paste magnet link" });
    await act(async () => { fireEvent.change(input, { target: { value: "test" } }); });
    await act(async () => { fireEvent.keyDown(input, { key: "Enter" }); });
    await screen.findByRole("table", { name: "Search results" });
    return input;
  }
  const rowTitles = () =>
    screen.getAllByRole("row").slice(1).map((row) => within(row).getAllByRole("cell")[0].textContent);
  const header = (name: string) => screen.getByRole("button", { name: new RegExp(`^${name}`) });
  const columnheader = (name: string) => header(name).closest("[role=columnheader]")!;

  it("starts sorted by seeders and shows a Date column", async () => {
    await setup();
    expect(rowTitles()).toEqual(["Bravo", "alpha", "Charlie", "Delta"]);
    expect(columnheader("Seeders").getAttribute("aria-sort")).toBe("descending");
    expect(columnheader("Name").getAttribute("aria-sort")).toBe("none");
    expect(screen.getByText("2024-03-01")).toBeTruthy();
  });

  it("re-sorts rows when a header is clicked, and flips on a second click", async () => {
    await setup();
    fireEvent.click(header("Name"));
    expect(rowTitles()).toEqual(["alpha", "Bravo", "Charlie", "Delta"]);
    expect(columnheader("Name").getAttribute("aria-sort")).toBe("ascending");
    fireEvent.click(header("Name"));
    expect(rowTitles()).toEqual(["Delta", "Charlie", "Bravo", "alpha"]);
    expect(columnheader("Name").getAttribute("aria-sort")).toBe("descending");

    fireEvent.click(header("Size"));
    expect(rowTitles()).toEqual(["Bravo", "Charlie", "alpha", "Delta"]);
    fireEvent.click(header("Source"));
    expect(rowTitles()).toEqual(["Delta", "Charlie", "alpha", "Bravo"]);
    fireEvent.click(header("Date"));
    expect(rowTitles()).toEqual(["alpha", "Delta", "Bravo", "Charlie"]);
  });

  it("keyboard selection follows the sorted order", async () => {
    const input = await setup();
    fireEvent.click(header("Name"));
    fireEvent.click(header("Name")); // Z→A: Delta, Charlie, Bravo, alpha
    await act(async () => { fireEvent.keyDown(input, { key: "ArrowDown" }); });
    // Sorted index 1 is Charlie; in the unsorted backend order index 1 is alpha.
    const selected = screen.getAllByRole("row").slice(1).filter((row) => row.getAttribute("aria-selected") === "true");
    expect(selected.map((row) => within(row).getAllByRole("cell")[0].textContent)).toEqual(["Charlie"]);
    await act(async () => { fireEvent.keyDown(input, { key: "Enter" }); });
    expect(addMagnet).toHaveBeenCalledTimes(1);
    expect(addMagnet).toHaveBeenCalledWith(RESULTS[2].magnet);
    expect(addMagnet).not.toHaveBeenCalledWith(RESULTS[1].magnet);
  });
});
