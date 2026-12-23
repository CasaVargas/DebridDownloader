import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

// Issue #115: Premiumize torrents showed "0 B" and "Invalid Date", no progress, and stayed on
// "Downloading" until a manual refresh.

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn().mockResolvedValue(null) }));
vi.mock("../contexts/MiniPlayerContext", () => ({
  useMiniPlayer: () => ({ openPreview: vi.fn(), loadingTorrentId: null }),
}));
vi.mock("../api/settings", () => ({ getSettings: vi.fn().mockResolvedValue({ download_folder: "/dl" }) }));
const { listTorrents, getTorrentInfo } = vi.hoisted(() => ({ listTorrents: vi.fn(), getTorrentInfo: vi.fn() }));
vi.mock("../api/torrents", () => ({ listTorrents, getTorrentInfo, deleteTorrent: vi.fn(), selectTorrentFiles: vi.fn() }));

import TorrentsPage from "../pages/TorrentsPage";
import { TooltipProvider } from "../components/ui";

const running = { id: "T1", filename: "Movie", hash: "", bytes: 0, progress: 42.7, status: "downloading", added: "", links: [], speed: 3.5 * 1024 * 1024 };
const ready = { ...running, bytes: 2048, progress: 100, status: "downloaded", added: "2023-11-14T22:13:20+00:00", speed: null };

const flush = () => act(async () => { await vi.advanceTimersByTimeAsync(0); });
const wait = (ms: number) => act(async () => { await vi.advanceTimersByTimeAsync(ms); });
const show = async () => { render(<TooltipProvider><TorrentsPage /></TooltipProvider>); await flush(); };

describe("Torrent progress (#115)", () => {
  beforeEach(() => { vi.useFakeTimers(); listTorrents.mockReset(); getTorrentInfo.mockReset(); });
  afterEach(() => { vi.useRealTimers(); });

  it("shows percent and speed, and a dash for an unknown size and date", async () => {
    listTorrents.mockResolvedValue([running]);
    await show();
    expect(screen.getByText("Downloading 42% · 3.5 MB/s")).toBeInTheDocument();
    expect(screen.getAllByText("—")).toHaveLength(2);
    expect(screen.queryByText(/Invalid/)).toBeNull();
  });

  it("refreshes itself until the torrent is ready, then stops", async () => {
    listTorrents.mockResolvedValueOnce([running]).mockRejectedValueOnce(new Error("offline")).mockResolvedValue([ready]);
    await show();
    await wait(10_000); // a failed refresh keeps the list
    expect(screen.getByText(/Downloading 42%/)).toBeInTheDocument();
    expect(screen.queryByText(/offline/)).toBeNull();
    await wait(10_000);
    expect(screen.getByText("Ready")).toBeInTheDocument();
    expect(screen.getByText("2.0 KB")).toBeInTheDocument();
    await wait(60_000);
    expect(listTorrents).toHaveBeenCalledTimes(3);
  });

  it("doesn't refresh when nothing is in progress", async () => {
    listTorrents.mockResolvedValue([ready]);
    await show();
    await wait(60_000);
    expect(listTorrents).toHaveBeenCalledTimes(1);
  });

  it("updates the open torrent when it becomes ready", async () => {
    listTorrents.mockResolvedValueOnce([running]).mockResolvedValue([ready]);
    getTorrentInfo.mockResolvedValueOnce({ ...running, files: [] })
      .mockResolvedValue({ ...ready, files: [{ id: 0, path: "movie.mkv", bytes: 2048, selected: true }] });
    await show();
    fireEvent.click(screen.getByText("Movie", { selector: "div" }));
    await flush();
    expect(screen.queryByText("movie.mkv")).toBeNull();
    await wait(10_000);
    expect(screen.getByText("movie.mkv")).toBeInTheDocument();
    expect(getTorrentInfo).toHaveBeenCalledTimes(2);
  });
});
