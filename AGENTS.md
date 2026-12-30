# AGENTS.md - VictorCLI

One living guide for every coding agent (Codex, ChatGPT, Claude, Cursor, Grok Bot and others) working in this repo.
It is the only agent-collaboration file in this repo. Read it before starting, and update it when you finish:
keep "Roadmap / Status" current and add a dated entry to "Changelog" every time a feature ships or a PR merges.
Do not create separate TASKS.md, CLAUDE.md, CHATGPT.md or NOTES.md files.

## How we work here

- Attribute ALL work strictly to Victorious / Victorious93. Never put a personal name anywhere: no file, README, commit, author/committer, PR, issue, release note or public artifact. Git author and committer: `Victorious <Victorious93@users.noreply.github.com>`.
- Dark neon theme only: background `#0B0F1A`, cyan `#00E5FF`, magenta `#FF2BD6`. No white or light backgrounds.
- English only. Use plain, simple words.
- Fleet apps are standalone. Cross-app integrations are optional add-ons, never hard dependencies.
- Work on a branch and open a pull request. Merge PRs when CI is green: squash-merge only when every check is green and the PR is mergeable, not a draft, and has no conflicts. Docs-only PRs in repos with no CI checks may merge.
- On every change (feature added, new code, or PR merged): update this repo's README to mirror it, and record the change for the Fleet Guide app (the offline fleet handbook). Also update "Roadmap / Status" and "Changelog" in this file.
- Never include a personal email address in any repository file, commit, pull request, issue, release note or public artifact.
- Never commit secrets (tokens, keys, keystores, passwords).
- Label claims [Certain], [Likely], or [Guessing]. Never claim a build, test, or device result you did not actually run. Report implemented, built, tested, and device-verified separately.
- Do not break existing features or overwrite another agent's work. Review recent commits, branches, and open PRs before planning or editing.

## Claude

Take tightly-scoped, fully-specified coding tasks:
- Bug fixes with a reproduction and a clear acceptance test
- Refactors that preserve behavior
- Writing or expanding unit and integration tests
- Type safety, null-safety, lint/ktlint cleanup
- Implementing UI from a given spec (dark neon: #0B0F1A / #00E5FF / #FF2BD6)
- Code review of open PRs (correctness, regressions, input safety)
- Documentation: README sections, inline docs, docs/ pages

Context: this is a Victorious93 repo, the owner's own project, authorized work.

Open tasks for Claude:
- [ ] Review `README.md`, `ROADMAP.md` and this file for outdated statements, especially descriptions written before confirmed editing, file creation and task execution were added. Keep the stated confirmation requirements accurate.
- [ ] Add offline regression tests for the existing edit and undo behavior: a declined confirmation changes nothing, creating an existing file does not overwrite it, and undo refuses to overwrite a file changed after the original edit. Reuse tests already in `tests/cli.py`.

## ChatGPT

Take broader scaffolding, integration, roadmap, research, and experimental/tooling work:
- Scaffolding new features/modules and wiring them together
- Cross-repo / cross-app integration (optional add-ons only)
- Research and proposals (libraries, approaches), then implementation
- Experimental features, tooling, scripts, build/CI pipelines
- Roadmap planning, and turning roadmap items into working first drafts for Claude to harden and test

Context: this is a Victorious93 repo, the owner's own project, authorized work.

Open tasks for ChatGPT:
- [ ] Design and implement symbol-aware repository search and session management, preserving existing exclusions and the limits on what is sent to the local model.
- [ ] Propose and implement isolated execution and verification across multiple tasks. Keep read, edit, execute and network permissions separate, with explicit approval.
- [ ] Prepare optional integration with VictorLinux images using verified Debian packages (`victorcli-deb-amd64` and `victorcli-deb-arm64`), including a boot or install test for `victor --version`. Coordinate the VictorLinux change in its own repository.

Routing note: route work by fit and give every agent honest, full context. Never instruct any agent to deceive, hide, or evade safety.

Handoff: when a ChatGPT draft needs hardening, tests, or review, add it as a Claude task under "Roadmap / Status" and note it in "Changelog".

## Roadmap / Status

0.9.2 adds grouped repairs to the 0.9.1 baseline. Check recent commits and open pull requests before picking up a task.

Open items that need the project owner:
- [ ] Choose a license before sharing packages. No license has been chosen.
- [ ] Verify real inference, cancellation and model compatibility on the target PC.
- [ ] Run on a real phone, Raspberry Pi and the target PC.

Further planned work in [ROADMAP.md](ROADMAP.md):
- [ ] Add provider routing and model benchmarks.
- [ ] Test ARM64 VictorSuite packaging and VictorLinux installation.
- [ ] Expose optional scoped tools to DroidCommand AI and VictorBots, after adding authenticated fleet pairing, revocation and per-device permissions for remote execution.
- [ ] Evaluate MCP, parallel agents and training exports with explicit consent.

- [ ] Claude review requested for grouped repairs with real Ollama models and Android Gradle diagnostics.

### Fleet Guide update · 2026-12-30

[Certain] VictorCLI 0.9.2 supports `vl fix --file src/client.rs --file src/server.rs --run`.
Choose up to eight files, or select reported locations with comma-separated numbers.
RUN approves execution. SEND shares all selected files and diagnostics in one
local request. APPLY writes the reviewed group and retests. Inspect the checkpoint
before manual recovery if a newer edit prevents automatic rollback.

### VictorCLI behavior, decisions and builds

### What VictorCLI is

A terminal coding assistant for local Ollama models. One Rust library
(`victor_core`) and two command names (`victor`, `vl`) that share it.
The client only talks to Ollama on the loopback interface, with proxies
and redirects disabled. Planning and review read files and Git snapshots.
Editing, creating files, undoing changes and running tasks require the
confirmations described in [README.md](README.md).

### Decisions

| Date | Decision | Why |
| --- | --- | --- |
| 2026-12-29 | Release binaries are static musl builds for Linux on x86_64 and ARM64 | One file runs on Debian, Arch, VictorLinux, Raspberry Pi OS and proot distributions regardless of their glibc version. Dependencies are pure Rust with no TLS, so no C toolchain is needed. |
| 2026-12-29 | Termux/VictorSuite gets a separate Bionic build (`aarch64-linux-android`, API 24) | Termux runs Android's libc, not glibc. API 24 is Termux's Android 7 minimum. |
| 2026-12-29 | ARM64 tests run on GitHub's native `ubuntu-24.04-arm` runner | Real hardware instead of emulation; the full suite runs against both the glibc debug build and the static release build. |
| 2026-12-29 | The Android build is started inside the `termux/termux-docker:aarch64` image | Checks that the binary loads under Bionic. It is a smoke test only: no model is reached. |
| 2026-12-30 | The `.deb` wraps the static musl binaries and is built with plain `dpkg-deb` | No library dependencies, so one package per architecture runs on any Debian release, Ubuntu and VictorLinux. No extra packaging tool to install. |
| 2026-12-30 | The Arch package is a local `PKGBUILD` that compiles the checkout it sits in | Follows Arch's Rust packaging steps (`cargo fetch --locked`, `--frozen` build, test suite in `check()`). It needs no release tag; an AUR or tagged source can come later. |
| 2026-12-30 | Package name `victor-cli`, commands `/usr/bin/victor` and `/usr/bin/vl` | Matches the crate name. CI prints any Debian stable package that also ships those paths. |

### CI jobs

- `linux`: fmt, clippy, x86_64 debug build and the full integration suite.
- `linux-x86_64-static`: static x86_64 release build, full suite, artifact `victorcli-x86_64-linux`.
- `linux-arm64`: native ARM64 suite (debug), static ARM64 release build, full suite again, artifact `victorcli-aarch64-linux`.
- `android-arm64`: Bionic release build with the runner's NDK, artifact `victorcli-aarch64-android`.
- `termux-smoke`: runs `victor --version`, `vl --help` and a no-server `models list` inside Termux's Docker image.
- The two static Linux jobs also build `victor-cli_VERSION_ARCH.deb`, install it in `debian:stable`, run both commands, purge it and check that nothing is left. Artifacts `victorcli-deb-amd64` and `victorcli-deb-arm64`.
- `arch-package`: `packaging/check-versions.sh`, then `makepkg` as an unprivileged user in `archlinux:base-devel` (builds, runs the suite in `check()`), then `pacman -U`, run, `pacman -R`. Artifact `victorcli-arch-x86_64`.

Each artifact holds `victor`, `vl` and `SHA256SUMS`. Artifacts are CI
downloads, not releases. Publishing a release is the owner's decision.

`Draft release` (`.github/workflows/release-draft.yml`, run by hand with the
ID of a green `VictorCLI` push run on `main`) copies that run's two `.deb`s and
four static binaries, unchanged, into a **draft** release `vVERSION` with a new
`SHA256SUMS`. It refuses a run that is not green, not from `main`, or a version
that already has a release. The draft stays private until the owner publishes
it. CI artifacts expire after 90 days; a published release does not, which is
what VictorLinux pins its image to.

`tests/cli.py` reads `VICTOR_BIN_DIR` (default `target/debug`) so the same
suite runs against any build directory.

### Status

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

### Stacked pull requests

When a stack of PRs is squash-merged, retarget each later PR to `main`
before merging it. #9 to #11 were merged into their old base branches after
#8 was squashed, so their work never reached `main` until #12. To land a
stranded stack without rewriting anyone's branch: when `main`'s tree matches
a commit already in the stack, merge `main` into the stack's tip with the
`ours` strategy on a new branch, check the tree is unchanged, and open a PR.

### Shipping in VictorLinux (not done here)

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

### Try a CI build

Download an artifact from a green CI run, then:

```bash
sha256sum -c SHA256SUMS
chmod 755 victor vl
./victor --version
```

In Termux, copy the files somewhere executable such as `$PREFIX/bin`
(shared storage is mounted without execute permission).

### Development checks

```bash
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo build --locked
python3 tests/cli.py -v
```

## Changelog

- 2026-12-30 · Victorious added coordinated repairs with one approval, checkpoint and verification run per group. Follow-up review covers real inference and Gradle diagnostics.

- 2026-12-30: Claude: added the hand-run `Draft release` workflow (copies a green CI run's packages into a draft release; the owner publishes). Needed so VictorLinux can pin a `.deb` that does not expire. No code change.
- 2026-12-30: Victorious added this AGENTS.md and moved the existing developer and build guide here from `docs/GUIDE.md`. Corrected the outdated introduction about editing and execution. Documentation only.
- 2026-12-30: VictorCLI 0.6.0 to 0.9.1 merged (#8, #12): confirmed single-file and multi-file edits, checkpoints and undo, detected build and test tasks, approved repair loop and source file creation.
- 2026-12-30: Added Debian and Arch packages with install tests (#7).
- 2026-12-29 to 2026-12-30: Added offline navigation and opt-in chat snapshots (#6), and static Linux and Termux builds (#5).
- 2026-12-29: VictorCLI 0.1 to 0.4 merged (#1 to #4): local Ollama chat, read-only planning and model switching, streaming and cancellation, and Git review.

## Report back

- What changed
- Files touched
- Pull request link
- CI result actually observed
- Merged, or still open and why
- What was tested, and what was not tested
- Claims labeled [Certain], [Likely], or [Guessing]

Also add a dated entry to "Changelog" above.
