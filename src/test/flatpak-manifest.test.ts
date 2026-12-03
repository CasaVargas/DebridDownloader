// @vitest-environment node
import { readFileSync, readdirSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";

const dir = resolve(__dirname, "../../packaging/flatpak");
const read = (name: string) => readFileSync(resolve(dir, name), "utf8");
const manifest = read("com.jonathan.debriddownloader.yml");

/** The `finish-args` list items, comments dropped. */
function finishArgs(yaml: string): string[] {
  const lines = yaml.split("\n");
  const start = lines.findIndex((l) => /^finish-args:\s*$/.test(l));
  expect(start).toBeGreaterThan(-1);
  const args: string[] = [];
  for (const line of lines.slice(start + 1)) {
    if (/^\S/.test(line)) break; // next top-level key
    const m = line.match(/^\s+-\s+(\S+)/);
    if (m) args.push(m[1]);
  }
  return args;
}

describe("Flatpak manifest", () => {
  const args = finishArgs(manifest);

  it("grants network and Secret Service (keyring) access", () => {
    expect(args).toContain("--share=network");
    expect(args).toContain("--talk-name=org.freedesktop.secrets");
  });

  it("never grants host or home filesystem access", () => {
    expect(args.length).toBeGreaterThan(0);
    expect(manifest).not.toMatch(/--filesystem=(host|home)\b/);
  });

  it("uses the GNOME runtime with the rust-stable and node20 SDK extensions", () => {
    expect(manifest).toMatch(/^runtime: org\.gnome\.Platform$/m);
    expect(manifest).toMatch(/org\.freedesktop\.Sdk\.Extension\.rust-stable/);
    expect(manifest).toMatch(/org\.freedesktop\.Sdk\.Extension\.node20/);
    expect(manifest).toMatch(/^\s+- cargo-sources\.json$/m);
    expect(manifest).toMatch(/^\s+- node-sources\.json$/m);
  });

  it("matches the Tauri identifier, so keyring entries and data paths carry over", () => {
    const conf = JSON.parse(readFileSync(resolve(__dirname, "../../src-tauri/tauri.conf.json"), "utf8"));
    expect(manifest).toMatch(new RegExp(`^id: ${conf.identifier.replace(/\./g, "\\.")}$`, "m"));
  });
});

describe("Flatpak desktop entry and metainfo", () => {
  it("the .desktop file handles magnet links", () => {
    const desktop = readdirSync(dir).filter((f) => f.endsWith(".desktop"));
    expect(desktop).toEqual(["com.jonathan.debriddownloader.desktop"]);
    expect(read(desktop[0])).toMatch(/^MimeType=.*x-scheme-handler\/magnet;/m);
  });

  it("the metainfo license matches src-tauri/Cargo.toml", () => {
    const cargo = readFileSync(resolve(__dirname, "../../src-tauri/Cargo.toml"), "utf8");
    const license = cargo.match(/^license = "([^"]+)"/m)?.[1];
    expect(license).toBe("GPL-3.0-or-later");
    expect(read("com.jonathan.debriddownloader.metainfo.xml")).toContain(
      `<project_license>${license}</project_license>`,
    );
  });
});
