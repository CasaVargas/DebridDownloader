import { call, isTauri } from "./transport";

/**
 * Whether the desktop app runs inside a Flatpak sandbox (`FLATPAK_ID` is set). Flathub delivers
 * updates there, so the in-app updater must not run. False outside the desktop app.
 */
export async function isFlatpak(): Promise<boolean> {
  if (!isTauri()) return false;
  return call<boolean>("is_flatpak");
}
