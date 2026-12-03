import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

// Whether the backend reports a Flatpak build (the `is_flatpak` command).
let flatpak = false;

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn((cmd: string) => Promise.resolve(cmd === "is_flatpak" ? flatpak : null)),
}));
vi.mock("@tauri-apps/api/app", () => ({ getVersion: vi.fn().mockResolvedValue("1.0.0") }));
vi.mock("@tauri-apps/plugin-process", () => ({ relaunch: vi.fn() }));
vi.mock("@tauri-apps/plugin-updater", () => ({ check: vi.fn().mockResolvedValue(null) }));

import { invoke } from "@tauri-apps/api/core";
import { check } from "@tauri-apps/plugin-updater";
import Sidebar from "../components/Sidebar";
import BackupSettings from "../pages/settings/BackupSettings";
import { TooltipProvider } from "../components/ui";

const tauriWindow = window as unknown as Record<string, unknown>;

beforeEach(() => {
  // Run the desktop (invoke) path, not the headless HTTP one.
  tauriWindow.__TAURI_INTERNALS__ = {};
  vi.mocked(check).mockClear();
  vi.mocked(invoke).mockClear();
});

afterEach(() => {
  delete tauriWindow.__TAURI_INTERNALS__;
});

function renderSidebar() {
  render(
    <TooltipProvider>
      <Sidebar activeView="torrents" onNavigate={() => {}} onSearchOpen={() => {}} onSettingsOpen={() => {}} onAboutOpen={() => {}} />
    </TooltipProvider>,
  );
}

describe("updater under Flatpak", () => {
  it("the sidebar skips the update check in a Flatpak build", async () => {
    flatpak = true;
    renderSidebar();
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("is_flatpak", undefined));
    await new Promise((r) => setTimeout(r, 20));
    expect(check).not.toHaveBeenCalled();
  });

  it("the sidebar checks for updates otherwise", async () => {
    flatpak = false;
    renderSidebar();
    await waitFor(() => expect(check).toHaveBeenCalledTimes(1));
  });

  it("settings has no update check in a Flatpak build", async () => {
    flatpak = true;
    render(<BackupSettings />);
    expect(await screen.findByText(/Updates are delivered through Flathub/)).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Check for Updates" })).toBeNull();
    expect(check).not.toHaveBeenCalled();
  });

  it("settings checks for updates otherwise", async () => {
    flatpak = false;
    render(<BackupSettings />);
    const button = await screen.findByRole("button", { name: "Check for Updates" });
    await waitFor(() => expect((button as HTMLButtonElement).disabled).toBe(false));
    fireEvent.click(button);
    await waitFor(() => expect(check).toHaveBeenCalledTimes(1));
    expect(await screen.findByText("You're on the latest version")).toBeTruthy();
  });
});
