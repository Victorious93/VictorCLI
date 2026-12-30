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

## CI jobs

- `linux`: fmt, clippy, x86_64 debug build and the full integration suite.
- `linux-x86_64-static`: static x86_64 release build, full suite, artifact `victorcli-x86_64-linux`.
- `linux-arm64`: native ARM64 suite (debug), static ARM64 release build, full suite again, artifact `victorcli-aarch64-linux`.
- `android-arm64`: Bionic release build with the runner's NDK, artifact `victorcli-aarch64-android`.
- `termux-smoke`: runs `victor --version`, `vl --help` and a no-server `models list` inside Termux's Docker image.

Each artifact holds `victor`, `vl` and `SHA256SUMS`. Artifacts are CI
downloads, not releases. Publishing a release is the owner's decision.

`tests/cli.py` reads `VICTOR_BIN_DIR` (default `target/debug`) so the same
suite runs against any build directory.

## Status

- 0.1 to 0.4 merged (chat, planning, streaming, Git review).
- ARM64, static Linux and Termux builds: in CI. Not yet run on a real phone,
  Raspberry Pi or the owner's PC with a live Ollama model.
- Next packaging steps: Debian `.deb` (amd64 and arm64) with an install test,
  then an Arch `PKGBUILD` checked with `makepkg`. Repository navigation is
  being built on `feat/navigation-sessions`.
- No license file yet. Packages need one before they are shared.

## Try a CI build

Download an artifact from a green CI run, then:

```bash
sha256sum -c SHA256SUMS
chmod 755 victor vl
./victor --version
```

In Termux, copy the files somewhere executable such as `$PREFIX/bin`
(shared storage is mounted without execute permission).
