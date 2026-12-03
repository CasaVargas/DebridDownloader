# Flatpak packaging

DebridDownloader ships as a Flatpak from our own signed repo, served by GitHub Pages at
`https://casavargas.app/DebridDownloader/flatpak/`. It is not on Flathub: Flathub does not accept
manifests written with AI assistance, and this one was.

## Installing

```sh
flatpak install --user https://casavargas.app/DebridDownloader/flatpak/DebridDownloader.flatpakref
flatpak run app.casavargas.DebridDownloader
```

That adds the `debriddownloader` remote, so `flatpak update` and the desktop's software center
deliver new versions. The `.flatpak` bundles on each GitHub release add the same remote. The
in-app updater is off under Flatpak.

## How a release is published

1. A `v*` tag starts `.github/workflows/flatpak.yml` next to `build.yml`. Prerelease tags (a
   version with a `-`) build but do not publish.
2. The `flatpak` job builds x86_64 and aarch64, each offline after its download phase.
3. The `publish` job merges both into one new repo signed with `FLATPAK_GPG_PRIVATE_KEY`, writes
   `DebridDownloader.flatpakref`, `DebridDownloader.flatpakrepo` and the public key, installs from
   the result as a check, then waits for `build.yml` to publish the GitHub release and attaches
   `flatpak-site.tar.gz` and one `.flatpak` bundle per architecture.
4. It starts `.github/workflows/pages.yml` on `main`, which builds `docs/` with Jekyll, unpacks
   `flatpak-site.tar.gz` from the newest release that has one into `/flatpak/`, and deploys.

The release archive is the only copy of the repo, so a docs-only deploy serves the same Flatpak
again, and rolling back means deleting that asset from the bad release and rerunning `pages.yml`.

Before tagging, add the version to `<releases>` in `app.casavargas.DebridDownloader.metainfo.xml`
(the tag build fails without it), along with the usual three version files.

## One-time setup

Both steps are needed before the first tagged release publishes anything.

**1. Signing key.** Create a key with no passphrase that is used for nothing else, store the
private half as a repository secret, and keep a backup offline. Every install trusts this key, so
losing it means every user has to add the remote again.

```sh
export GNUPGHOME="$(mktemp -d)"
gpg --batch --pinentry-mode loopback --passphrase '' \
  --quick-generate-key "DebridDownloader Flatpak <flatpak@casavargas.app>" ed25519 sign never
gpg --armor --export-secret-keys > flatpak-signing-key.asc   # back this file up, then delete it here
gh secret set FLATPAK_GPG_PRIVATE_KEY --repo CasaVargas/DebridDownloader < flatpak-signing-key.asc
```

**2. Pages source.** Switch Pages from the branch build of `main:/docs` to GitHub Actions
(Settings, Pages, Source), or:

```sh
gh api -X PUT repos/CasaVargas/DebridDownloader/pages -f build_type=workflow
gh workflow run pages.yml --ref main
```

Until that switch `pages.yml` exits without deploying and the branch build keeps serving the
site. To go back: `gh api -X PUT repos/CasaVargas/DebridDownloader/pages -f build_type=legacy
-f 'source[branch]=main' -f 'source[path]=/docs'`.

## Trying the publish job without a release

Run the Flatpak workflow by hand with `publish_dry_run` checked. It signs with a throwaway key,
runs the same merge and install check, and leaves the result as the `flatpak-publish-dry-run`
workflow artifact. Nothing is attached to a release and the site is not touched.

## Building locally (Linux)

```sh
./generate-sources.sh
flatpak-builder --force-clean --user --install-deps-from=flathub --download-only build-dir app.casavargas.DebridDownloader.yml
flatpak-builder --force-clean --user --disable-download --install build-dir app.casavargas.DebridDownloader.yml
```
