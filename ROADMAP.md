# VictorCLI roadmap

## 0.1 · Initial implementation

- [x] Reusable Rust library and Linux terminal client
- [x] Ollama model listing and selection, one-shot prompts and bounded chat
- [x] Explicit piped context and mock integration tests
- [ ] Verify real inference, cancellation and model compatibility on the target PC

## Next · Read-only repository assistance

- Add streaming and cancellation. Drop interrupted turns from history.
- Implement `victor plan` with a preview of selected paths and a context budget.
  Honor AGENTS.md within the workspace and exclude ignored files and credentials.
  Test traversal, symlinks and untrusted instructions in source files.
- Add a review command for staged changes with line references and no mutations.

## Controlled editing and execution

- Preview patches, preserve dirty work, reject stale edits and test rollback.
- Separate read, edit, execution and network permissions. Require explicit grants.
- Add isolated build and test runners with timeouts, audit logs and bounded retries.
- Integrate GitHub pull requests with CI checks before merge.

## Shared engine and fleet

- Add opt-in session storage, provider routing and model benchmarks.
- Test ARM64 VictorSuite packaging and VictorLinux installation.
- Expose scoped tools to DroidCommand AI and VictorBots. Add authenticated fleet
  pairing, revocation and per-device permissions before remote execution.
- Evaluate MCP, parallel agents and training exports with explicit consent.
