# AUR packages

| Package | Builds | Source |
|---|---|---|
| [`wavewm`](wavewm/PKGBUILD) | the latest release | GitHub tag tarball `v$pkgver` |
| [`wavewm-git`](wavewm-git/PKGBUILD) | the latest `main` | `git+https://github.com/Kosava/WaveWM.git` |

The root [`PKGBUILD`](../../PKGBUILD) builds the checkout it is in (`makepkg -si` in a clone). All three share
the same `depends`, `optdepends` and `build`/`check`/`package` steps; `tests/packaging_check.sh` checks that,
that `pkgver` matches `Cargo.toml`, that `.SRCINFO` is fresh and that every shared library the programs
link against comes from a package in `depends`.

## Releasing a new version

1. Set the version in `Cargo.toml` (`[workspace.package] version`), add a `CHANGELOG.md` section, set
   `pkgver` in `PKGBUILD` and `packaging/aur/wavewm/PKGBUILD` (`pkgrel=1`).
2. `cargo update -w`, run the tests, commit, then tag and push:
   `git tag -a v0.3.0 -m "WaveWM 0.3.0" && git push origin main --tags`
3. In `packaging/aur/wavewm/`: `updpkgsums && makepkg --printsrcinfo > .SRCINFO && makepkg -f`
   (on a machine without pacman: `tools/packaging/srcinfo.sh packaging/aur/wavewm`).
4. Publish to the AUR (once: `ssh-keygen`, add the public key in your AUR account).
   `wavewm` depends on `wavepanel-qt`, so the panel has to be on the AUR first: its AUR files are in the
   WavePanel repository (`packaging/aur/wavepanel-qt` and `wavepanel-qt-git`) and go up the same way.
   ```sh
   git clone ssh://aur@aur.archlinux.org/wavewm.git aur-wavewm
   cp packaging/aur/wavewm/{PKGBUILD,.SRCINFO,wavewm.install} aur-wavewm/
   cd aur-wavewm && git add -A && git commit -m "Update to 0.3.0" && git push
   ```
   The same for `wavewm-git` (its `pkgver` updates itself when built; push it again only when the
   PKGBUILD changes).
5. Optional check before pushing: `namcap PKGBUILD` and `namcap wavewm-*.pkg.tar.zst`.
