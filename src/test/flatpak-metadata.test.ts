// @vitest-environment node
// Static checks on the Flatpak .desktop file and AppStream metainfo. CI's desktop-file-validate and
// appstreamcli validate cover the formats; these pin the values the app depends on.
import { readFileSync, readdirSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";

const APP_ID = "app.casavargas.DebridDownloader";
const root = resolve(__dirname, "../..");
const dir = resolve(root, "packaging/flatpak");
const read = (path: string) => readFileSync(path, "utf8");

const desktop = read(resolve(dir, `${APP_ID}.desktop`));
const metainfo = read(resolve(dir, `${APP_ID}.metainfo.xml`));

/** `Key=value` pairs of the `[Desktop Entry]` group. */
function desktopEntry(text: string): Record<string, string> {
  const entry: Record<string, string> = {};
  let inGroup = false;
  for (const raw of text.split("\n")) {
    const line = raw.trim();
    if (line.startsWith("[")) {
      inGroup = line === "[Desktop Entry]";
      continue;
    }
    const eq = line.indexOf("=");
    if (inGroup && eq > 0 && !line.startsWith("#")) {
      entry[line.slice(0, eq)] = line.slice(eq + 1);
    }
  }
  return entry;
}

function tag(xml: string, name: string): string[] {
  const re = new RegExp(`<${name}(?:\\s[^>]*)?>([^<]*)</${name}>`, "g");
  return [...xml.matchAll(re)].map((m) => m[1].trim());
}

describe("Flatpak .desktop file", () => {
  const entry = desktopEntry(desktop);

  it("is the only .desktop file and is named after the app id", () => {
    const files = readdirSync(dir).filter((f) => f.endsWith(".desktop"));
    expect(files).toEqual([`${APP_ID}.desktop`]);
  });

  it("registers the magnet: URI scheme handler", () => {
    expect(desktop).toContain("x-scheme-handler/magnet");
    expect(entry.MimeType.split(";")).toContain("x-scheme-handler/magnet");
  });

  it("passes the magnet URI to the desktop binary", () => {
    // %u hands the clicked magnet link to the app; it lands in the deep-link/CLI-args handler.
    expect(entry.Exec).toBe("debriddownloader %u");
  });

  it("uses the app id as its icon name", () => {
    expect(entry.Type).toBe("Application");
    expect(entry.Icon).toBe(APP_ID);
  });
});

describe("Flatpak AppStream metainfo", () => {
  it("uses the app id and launches the matching .desktop file", () => {
    expect(tag(metainfo, "id")).toEqual([APP_ID]);
    expect(metainfo).toContain(`<launchable type="desktop-id">${APP_ID}.desktop</launchable>`);
  });

  it("lists the current app version as its newest release", () => {
    // The tag build of flatpak.yml refuses to publish a version the metainfo does not list.
    const version = JSON.parse(read(resolve(root, "package.json"))).version;
    expect(metainfo.match(/<release version="([^"]+)"/)?.[1]).toBe(version);
  });

  it("declares the same license as src-tauri/Cargo.toml", () => {
    const cargo = read(resolve(root, "src-tauri/Cargo.toml"));
    const license = cargo.match(/^license\s*=\s*"([^"]+)"/m)?.[1];
    expect(license).toBe("GPL-3.0-or-later");
    expect(tag(metainfo, "project_license")).toEqual([license]);
    expect(tag(metainfo, "metadata_license")).toEqual(["CC0-1.0"]);
  });

  it("provides the magnet mediatype and the desktop binary", () => {
    expect(tag(metainfo, "mediatype")).toContain("x-scheme-handler/magnet");
    expect(tag(metainfo, "binary")).toContain("debriddownloader");
  });

  it("lists at least one dated release", () => {
    expect(metainfo).toMatch(/<release\s+version="\d+\.\d+\.\d+"\s+date="\d{4}-\d{2}-\d{2}"/);
  });
});
