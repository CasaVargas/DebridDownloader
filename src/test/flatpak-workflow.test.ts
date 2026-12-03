// @vitest-environment node
// Grep-based checks on the Flatpak CI workflow (#100): it runs on ubuntu-24.04, validates the
// .desktop file and metainfo, generates the offline sources, downloads them, then builds the
// manifest with flatpak-builder --force-clean and --disable-download. On stable tags it publishes a
// signed repo. build.yml stays untouched.
import { existsSync, readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";

const APP_ID = "app.casavargas.DebridDownloader";
const root = resolve(__dirname, "../..");
const workflowPath = resolve(root, ".github/workflows/flatpak.yml");
const workflow = existsSync(workflowPath) ? readFileSync(workflowPath, "utf8") : "";

/** The `run:` commands of the workflow, one string per line of shell. */
function runLines(yaml: string): string[] {
  const out: string[] = [];
  const lines = yaml.split("\n");
  for (let i = 0; i < lines.length; i++) {
    const m = lines[i].match(/^(\s*)(?:-\s+)?run:\s*(.*)$/);
    if (!m) continue;
    if (m[2] && m[2] !== "|") {
      out.push(m[2].trim());
      continue;
    }
    const indent = m[1].length;
    for (let j = i + 1; j < lines.length; j++) {
      const l = lines[j];
      if (l.trim() === "") continue;
      if (l.match(/^\s*/)![0].length <= indent) break;
      out.push(l.trim());
    }
  }
  return out;
}

describe("Flatpak CI workflow", () => {
  const runs = runLines(workflow);
  const builder = runs.filter((r) => r.startsWith("flatpak-builder "));

  it("exists and builds x86_64 and aarch64 on ubuntu-24.04, without the Flatpak PPA", () => {
    expect(workflow).not.toBe("");
    expect(workflow).toMatch(/^\s+runner: ubuntu-24\.04$/m);
    expect(workflow).toMatch(/^\s+runner: ubuntu-24\.04-arm$/m);
    expect(workflow).toMatch(/^\s+runs-on: \$\{\{ matrix\.runner \}\}$/m);
    // 22.04's flatpak-builder 1.2 breaks the appindicator module, and the PPA was unreliable.
    expect(runs.join("\n")).not.toMatch(/add-apt-repository/);
    expect(runs.join("\n")).toMatch(/dpkg --compare-versions .*flatpak-builder\)" ge 1\.4/);
  });

  it("installs flatpak-builder, appstream and desktop-file-utils", () => {
    expect(runs.join("\n")).toMatch(/apt-get install -y .*flatpak-builder/);
    expect(runs.join("\n")).toMatch(/apt-get install -y .*appstream/);
    expect(runs.join("\n")).toMatch(/apt-get install -y .*desktop-file-utils/);
  });

  it("validates the desktop file (with the magnet handler) and the AppStream metadata", () => {
    expect(runs).toContain("desktop-file-validate packaging/flatpak/*.desktop");
    expect(runs).toContain("grep -q 'x-scheme-handler/magnet' packaging/flatpak/*.desktop");
    expect(runs).toContain("appstreamcli validate --no-net packaging/flatpak/*.metainfo.xml");
  });

  it("generates the offline sources before any flatpak-builder step", () => {
    const gen = runs.findIndex((r) => r.includes("packaging/flatpak/generate-sources.sh"));
    const firstBuilder = runs.findIndex((r) => r.startsWith("flatpak-builder "));
    expect(gen).toBeGreaterThanOrEqual(0);
    expect(firstBuilder).toBeGreaterThan(gen);
  });

  it("downloads first, then builds the manifest offline with --force-clean --disable-download", () => {
    expect(builder).toHaveLength(2);
    const [download, build] = builder;
    expect(download).toContain("--download-only");
    expect(download).toContain("--install-deps-from=flathub");
    expect(build).toContain("--force-clean");
    expect(build).toContain("--disable-download");
    expect(build).not.toContain("--download-only");
    for (const cmd of builder) expect(cmd).toMatch(/"\$\{APP_ID\}\.yml"$/);
    expect(workflow).toMatch(new RegExp(`^\\s+APP_ID: ${APP_ID.replace(/\./g, "\\.")}$`, "m"));
    expect(existsSync(resolve(root, "packaging/flatpak", `${APP_ID}.yml`))).toBe(true);
  });

  it("publishes a signed repo for stable tags only, and builds the branch the manifest names", () => {
    expect(workflow).toMatch(/^\s+tags: \["v\*"\]$/m);
    expect(workflow).toContain("!contains(github.ref_name, '-')");
    expect(workflow).toContain("secrets.FLATPAK_GPG_PRIVATE_KEY");
    // Both commands span several lines, so match across the continuation.
    expect(workflow).toMatch(/flatpak build-commit-from [^\n]*\\\n\s+--gpg-sign=/);
    expect(workflow).toMatch(/flatpak build-update-repo [^\n]*--default-branch="\$\{BRANCH\}"/);
    const branch = workflow.match(/^\s+BRANCH: (\S+)$/m)?.[1];
    const manifest = readFileSync(resolve(root, "packaging/flatpak", `${APP_ID}.yml`), "utf8");
    expect(manifest).toMatch(new RegExp(`^default-branch: ${branch}$`, "m"));
  });

  it("never uploads to a release or redeploys the site from a dry run", () => {
    for (const name of ["Attach to the GitHub release", "Redeploy the site with the new repo"]) {
      const at = workflow.indexOf(`- name: ${name}`);
      expect(at).toBeGreaterThan(0);
      expect(workflow.slice(at).split("\n")[1].trim()).toBe("if: env.DRY_RUN != 'true'");
    }
  });

  it("leaves build.yml (the updater's latest.json source) without Flatpak steps", () => {
    const buildYml = readFileSync(resolve(root, ".github/workflows/build.yml"), "utf8");
    expect(buildYml).not.toMatch(/flatpak/i);
  });
});
