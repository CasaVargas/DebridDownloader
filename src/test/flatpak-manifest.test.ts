// @vitest-environment node
// Grep-based checks on the Flatpak manifest (#99): sandbox permissions in finish-args, the runtime
// and SDK extensions, and the offline cargo/npm sources that generate-sources.sh writes.
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";

const APP_ID = "app.casavargas.DebridDownloader";
const root = resolve(__dirname, "../..");
const dir = resolve(root, "packaging/flatpak");
const read = (path: string) => readFileSync(path, "utf8");
const manifest = read(resolve(dir, `${APP_ID}.yml`));

/** The `finish-args` list items, comments dropped. */
function finishArgs(yaml: string): string[] {
  const lines = yaml.split("\n");
  const start = lines.findIndex((l) => /^finish-args:\s*$/.test(l));
  if (start < 0) return [];
  const args: string[] = [];
  for (const line of lines.slice(start + 1)) {
    if (/^\S/.test(line) && !line.startsWith("#")) break; // next top-level key
    const m = line.match(/^\s+-\s+(\S+)/);
    if (m) args.push(m[1]);
  }
  return args;
}

describe("Flatpak manifest finish-args", () => {
  const args = finishArgs(manifest);

  it("grants network and Secret Service (keyring) access", () => {
    expect(args).toContain("--share=network");
    expect(args).toContain("--talk-name=org.freedesktop.secrets");
  });

  it("may own the D-Bus name tauri-plugin-single-instance registers", () => {
    // The plugin owns `<Tauri identifier>.SingleInstance`, which is not under the Flatpak app id.
    const conf = JSON.parse(read(resolve(root, "src-tauri/tauri.conf.json")));
    expect(args).toContain(`--own-name=${conf.identifier}.SingleInstance`);
  });

  it("never grants host or home filesystem access", () => {
    expect(args.length).toBeGreaterThan(0);
    expect(args.filter((a) => /^--filesystem=(host|home)\b/.test(a))).toEqual([]);
    expect(manifest).not.toMatch(/--filesystem=(host|home)\b/);
  });
});

describe("Flatpak manifest build", () => {
  it("uses the app id the packaging files are named after", () => {
    expect(manifest).toMatch(new RegExp(`^id: ${APP_ID.replace(/\./g, "\\.")}$`, "m"));
    expect(manifest).toMatch(/^command: debriddownloader$/m);
  });

  it("builds the stable branch the published .flatpakref points at", () => {
    expect(manifest).toMatch(/^default-branch: stable$/m);
  });

  it("uses the GNOME runtime with the rust-stable and node24 SDK extensions", () => {
    expect(manifest).toMatch(/^runtime: org\.gnome\.Platform$/m);
    expect(manifest).toMatch(/^sdk: org\.gnome\.Sdk$/m);
    expect(manifest).toMatch(/^\s+- org\.freedesktop\.Sdk\.Extension\.rust-stable$/m);
    expect(manifest).toMatch(/^\s+- org\.freedesktop\.Sdk\.Extension\.node24$/m);
  });

  it("builds from the generated offline cargo and npm sources", () => {
    expect(manifest).toMatch(/^\s+- cargo-sources\.json$/m);
    expect(manifest).toMatch(/^\s+- node-sources\.json$/m);
    expect(manifest).toMatch(/cargo build --offline/);
    expect(manifest).toMatch(/npm ci --offline/);
  });

  it("generates the offline sources from the lockfiles and keeps them out of git", () => {
    const script = read(resolve(dir, "generate-sources.sh"));
    expect(script).toMatch(/flatpak-cargo-generator\.py" "\$ROOT\/src-tauri\/Cargo\.lock" -o "\$HERE\/cargo-sources\.json"/);
    expect(script).toMatch(/flatpak-node-generator" npm "\$ROOT\/package-lock\.json" -o "\$HERE\/node-sources\.json"/);
    const ignored = read(resolve(dir, ".gitignore")).split("\n");
    expect(ignored).toEqual(expect.arrayContaining(["cargo-sources.json", "node-sources.json"]));
  });

  it("installs the .desktop file and metainfo that live next to it", () => {
    expect(manifest).toContain("packaging/flatpak/${FLATPAK_ID}.desktop");
    expect(manifest).toContain("packaging/flatpak/${FLATPAK_ID}.metainfo.xml");
    expect(manifest).toMatch(/install -Dm755 src-tauri\/target\/release\/debriddownloader /);
  });
});
