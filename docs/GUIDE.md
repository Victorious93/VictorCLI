# VictorCLI living guide

Victorious Framework · records decisions, progress and how to continue.
Keep this file current with every change that affects architecture,
builds or scope.

## What VictorCLI is

A terminal coding assistant for local Ollama models. One Rust library
(`victor_core`) and two command names (`victor`, `vl`) that share it.
The client only talks to Ollama on the loopback interface, with proxies
and redirects disabled. Planning and review read files and Git snapshots;
nothing edits files or runs model suggestions.

## Decisions

| Date | Decision | Why |
| --- | --- | --- |
| 2026-12-29 | Release binaries are static musl builds for Linux on x86_64 and ARM64 | One file runs on Debian, Arch, VictorLinux, Raspberry Pi OS and proot distributions regardless of their glibc version. Dependencies are pure Rust with no TLS, so no C toolchain is needed. |
| 2026-12-29 | Termux/VictorSuite gets a separate Bionic build (`aarch64-linux-android`, API 24) | Termux runs Android's libc, not glibc. API 24 is Termux's Android 7 minimum. |
| 2026-12-29 | ARM64 tests run on GitHub's native `ubuntu-24.04-arm` runner | Real hardware instead of emulation; the full suite runs against both the glibc debug build and the static release build. |
| 2026-12-29 | The Android build is started inside the `termux/termux-docker:aarch64` image | Checks that the binary loads under Bionic. It is a smoke test only: no model is reached. |
| 2026-12-30 | The `.deb` wraps the static musl binaries and is built with plain `dpkg-deb` | No library dependencies, so one package per architecture runs on any Debian release, Ubuntu and VictorLinux. No extra packaging tool to install. |
| 2026-12-30 | The Arch package is a local `PKGBUILD` that compiles the checkout it sits in | Follows Arch's Rust packaging steps (`cargo fetch --locked`, `--frozen` build, test suite in `check()`). It needs no release tag; an AUR or tagged source can come later. |
| 2026-12-30 | Package name `victor-cli`, commands `/usr/bin/victor` and `/usr/bin/vl` | Matches the crate name. CI prints any Debian stable package that also ships those paths. |

## CI jobs

- `linux`: fmt, clippy, x86_64 debug build and the full integration suite.
- `linux-x86_64-static`: static x86_64 release build, full suite, artifact `victorcli-x86_64-linux`.
- `linux-arm64`: native ARM64 suite (debug), static ARM64 release build, full suite again, artifact `victorcli-aarch64-linux`.
- `android-arm64`: Bionic release build with the runner's NDK, artifact `victorcli-aarch64-android`.
- `termux-smoke`: runs `victor --version`, `vl --help` and a no-server `models list` inside Termux's Docker image.
- The two static Linux jobs also build `victor-cli_VERSION_ARCH.deb`, install it in `debian:stable`, run both commands, purge it and check that nothing is left. Artifacts `victorcli-deb-amd64` and `victorcli-deb-arm64`.
- `arch-package`: `packaging/check-versions.sh`, then `makepkg` as an unprivileged user in `archlinux:base-devel` (builds, runs the suite in `check()`), then `pacman -U`, run, `pacman -R`. Artifact `victorcli-arch-x86_64`.

Each artifact holds `victor`, `vl` and `SHA256SUMS`. Artifacts are CI
downloads, not releases. Publishing a release is the owner's decision.

`tests/cli.py` reads `VICTOR_BIN_DIR` (default `target/debug`) so the same
suite runs against any build directory.

## Status

- 0.1 to 0.4 merged (chat, planning, streaming, Git review).
- ARM64, static Linux and Termux builds: in CI. Not yet run on a real phone,
  Raspberry Pi or the owner's PC with a live Ollama model.
- 0.5.0 navigation and chat snapshots merged (#6).
- 0.6.0 to 0.9.1 merged: confirmed single- and multi-file edits with
  checkpoints and undo, detected build and test tasks (fixed Cargo, Gradle
  wrapper and Python commands, run only with `--run` and a typed
  confirmation, with timeouts), the approved repair loop and source file
  creation. #8 reached main directly; #9 to #11 landed through #12.
- Debian and Arch packages: in CI (see above). Not installed on the owner's PC yet.
- No license file yet. The packages say "no license chosen, all rights
  reserved" until one is added. Choose one before sharing packages.

## Stacked pull requests

When a stack of PRs is squash-merged, retarget each later PR to `main`
before merging it. #9 to #11 were merged into their old base branches after
#8 was squashed, so their work never reached `main` until #12. To land a
stranded stack without rewriting anyone's branch: when `main`'s tree matches
a commit already in the stack, merge `main` into the stack's tip with the
`ours` strategy on a new branch, check the tree is unchanged, and open a PR.

## Shipping in VictorLinux (not done here)

VictorLinux (Victorious93/VictorLinux) builds Debian-based images and already
packages its own files as `.deb`s. To include VictorCLI it would need:

1. A build step that downloads `victorcli-deb-amd64` (and `-arm64` for ARM
   images) from a green VictorCLI run, checks its SHA-256, and installs it
   into the image with `apt-get install ./victor-cli_*.deb`. Later this can
   come from a signed apt repository with the rest of VictorLinux.
2. Ollama in the image (or a documented install step), since VictorCLI only
   talks to a local Ollama on 127.0.0.1:11434.
3. A boot or install test that runs `victor --version`.

No VictorLinux change is made from this repository.

## Try a CI build

Download an artifact from a green CI run, then:

```bash
sha256sum -c SHA256SUMS
chmod 755 victor vl
./victor --version
```

In Termux, copy the files somewhere executable such as `$PREFIX/bin`
(shared storage is mounted without execute permission).
