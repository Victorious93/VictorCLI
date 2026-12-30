# VictorCLI roadmap

## 0.1 · Initial implementation

- [x] Reusable Rust library and Linux terminal client
- [x] Ollama model listing and selection, one-shot prompts and bounded chat
- [x] Explicit piped context and mock integration tests
- [ ] Verify real inference, cancellation and model compatibility on the target PC

## 0.2 · Read-only planning

- [x] Offline preview, scoped file selection and confirmation before inference
- [x] Bounded source ranking, AGENTS.md context and local exclusions
- [x] Model switching with isolated conversation histories

## 0.3 · Streaming and cancellation

- [x] Incremental Ollama replies and buffered output for scripts
- [x] Interrupt pending or streaming replies without losing earlier chat turns
- [x] Exercise cancellation, truncated streams and server errors on Linux

## 0.4 · Git review

- [x] Review staged changes and the latest commit using both command names
- [x] Preview numbered patches offline, filter by path and confirm before inference
- [x] Test first-parent merges, staged isolation and index preservation

## Builds and packages

- [x] Static x86_64 and ARM64 Linux binaries, tested in CI on both architectures
- [x] Termux/VictorSuite Android build with a smoke test in Termux's Docker image
- [x] Debian packages for amd64 and arm64, installed and removed on Debian stable in CI
- [x] Arch PKGBUILD built, tested, installed and removed with makepkg and pacman in CI
- [ ] Ship the Debian package in VictorLinux images
- [ ] Choose a license before sharing packages
- [ ] Run on a real phone, Raspberry Pi and the target PC

## Next · Repository navigation

- [x] 0.5 · Search eligible local source with path and line references.
- [x] 0.5 · Inspect Git status and staged or unstaged diffs without inference.
- [x] 0.5 · Save named, directory-scoped chat snapshots and inspect or resume them.
- [ ] Add symbol-aware search and session management.

## Controlled editing and execution

- [x] 0.6 · Preview and approve one exact replacement, checkpoint local content and undo offline.
- [x] 0.7 · Preview edits across 2–8 existing files, approve a subset and undo by group.
- [x] 0.9.1 · Create source files and optional parents with preview, explicit approval, no overwrite and guarded undo.
- Separate read, edit, execution and network permissions. Require explicit grants.
- [x] 0.8 · Detect Cargo, Gradle wrapper and Python tasks. Require explicit terminal approval for execution.
- [x] 0.8 · Add process-group cancellation, timeouts and optional local result metadata.
- [x] 0.9 · Capture limited diagnostics, approve single-file repair proposals, rerun and roll back failed attempts.
- [x] 0.9 · Locate candidate files in failure logs, offer a choice for ambiguous results and support offline diagnosis.
- [x] 0.9.2 · Repair up to eight files in one request, verify together and roll back as a group.
- [ ] Isolate execution and extend verification to multiple tasks.
- Integrate GitHub pull requests with CI checks before merge.

## Shared engine and fleet

- Add provider routing and model benchmarks.
- Test ARM64 VictorSuite packaging and VictorLinux installation.
- Expose scoped tools to DroidCommand AI and VictorBots. Add authenticated fleet
  pairing, revocation and per-device permissions before remote execution.
- Evaluate MCP, parallel agents and training exports with explicit consent.
