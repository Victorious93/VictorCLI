# VictorCLI

A terminal coding assistant by Victorious. One installation provides both **`victor`** and
**`vl`**. They share the same commands, options and environment variables.
Use either name anywhere in the examples. No shell alias is required.

## Start on Linux

Install stable Rust with Cargo and run [Ollama](https://ollama.com/) with a
local chat model installed. From the repository root run

```bash
cargo install --locked --path .
vl models list
victor --model qwen3:8b "Explain Rust ownership in three lines"
export VICTOR_MODEL=qwen3:8b
victor
```

Replace `qwen3:8b` with a name from the list. The flag overrides the environment.
If exactly one eligible model exists, selection is automatic. Use `/clear` to
forget the current conversation or `/exit` to quit.
The session retains up to eight complete exchanges within 128 KiB in memory.

Use `/model` to show the current model. `/model NAME` starts a clean session
on success. A failed switch preserves the current conversation.

## Create a source file

Choose the destination yourself. By default, VictorCLI previews the complete
file as escaped lines without writing anything. With `--apply`, a new proposal
is generated and shown for review. Type **APPLY** to confirm that exact text.

```bash
vl create --parents src/ui/Status.kt "Write a Kotlin status data class"
victor create --apply --parents src/ui/Status.kt "Write a Kotlin status data class"
printf '%s\\n' 'fn main() {}' | vl create --apply --stdin src/example.rs
```

Generation sends the requested path and instruction to your configured Ollama
server. Use `create --stdin` for exact local UTF-8 input without inference.
Piped input cannot provide approval. Confirmation uses the controlling terminal.

- Missing directories require `--parents`. New directories use mode 0700 and
  files use 0600. Creation requires a filesystem supporting hard links and
  Unix permissions. Use private app storage in Termux.
- Existing destinations, linked parents, hidden or sensitive paths, common
  output directories and paths excluded by local .gitignore files are rejected.
  The text limit is 60,000 bytes.
- Use `vl checkpoints` to find the creation ID beginning with **c**.
  `vl undo ID` previews removal. `vl undo --apply ID` removes only the unchanged
  created file after confirmation. Parent directories and the unencrypted
  creation checkpoint remain. There is no automatic redo for file removal.
  Avoid concurrent modifications during undo.

## Edit a single source file

From a trusted project directory, name one existing file and describe one change.
Both commands send the entire selected file and task to the configured local Ollama server.
Check for sensitive content first. The model must return exactly one JSON replacement.

```bash
vl edit src/main.kt "Rename the local variable total to subtotal"
victor edit --apply src/main.kt "Rename the local variable total to subtotal"
vl checkpoints
```

The first command only previews a proposal. The second generates a fresh proposal.
Review the escaped removed and added lines in the terminal, then type **APPLY**
to accept that specific change. Any other answer cancels. The edit command does not stage
changes, execute generated commands or run tests. Check the result with `vl diff`.

Use `vl undo ID` to preview the inverse change and `vl undo --apply ID` to confirm
it offline in the same directory. Replace ID with the number printed after a write.
Each write, including undo, creates a new owner-only, unencrypted `.edit` checkpoint
beside saved sessions. It contains both file versions. Keep this directory private.

- Only eligible, owner-writable UTF-8 files up to 60,000 bytes are supported.
  The encoded prompt must fit 64 KiB. Links and ambiguous replacements are refused.
- The CLI checks file contents and permissions again before replacing the file.
  Undo refuses later changes. Avoid concurrent writers during the final rename.
- Atomic replacement preserves ordinary permission bits. It can change ownership
  metadata such as group, ACLs or extended attributes. Use ordinary source files.

## Review several edits together

Choose two to eight existing source files and separate the shared instruction
from the paths with `--`. Quote paths containing spaces.

```bash
vl edit --files src/client.rs tests/client.rs -- "Rename retry_delay to backoff_delay"
victor edit --apply --files src/client.rs tests/client.rs -- "Rename retry_delay to backoff_delay"
```

Both commands send each selected file to the configured local Ollama server in a
separate request. The model sees one file at a time. Every file must have a
valid, unique replacement before selection starts. A fresh run generates new
proposals. Preview without `--apply` makes no writes.

With `--apply`, use **y** to include a proposal, **n** or Enter to skip it,
and **q** to cancel the batch. Review the selected changes together, then
type **APPLY**. Check that skipped changes do not leave callers out of sync.
One checkpoint covers exactly the approved files. Use `vl checkpoints` to
find the ID, then `vl undo ID` to preview or `vl undo --apply ID` to restore.

Each file is replaced atomically, but a batch spans multiple writes. VictorCLI
checks all selected files before starting and each file again before replacing
it. If a write fails, it attempts to reverse earlier writes in reverse order.
After an interruption, undo skips files already matching their original state
and refuses to overwrite unrelated changes. If rollback reports a conflict,
inspect the affected files and the checkpoint before continuing.

## Preview and run project tasks

Run from the project root. These commands work without Ollama.

```bash
vl tasks
vl build
vl test --system cargo
vl test --run --timeout 300 --record
vl tasks --history
```

`build` and `test` only preview the command unless you add `--run` and type
**RUN** in a terminal. Check the directory and command before approving.
No arbitrary shell arguments or model-generated commands are accepted.
**Use trusted projects only.** Project scripts, plugins and tests run as your
user, inherit your environment and can write files and access the network.
This is not a sandbox. The runner passes no interactive input to the child.

| System | Detected by | Build | Test |
| --- | --- | --- | --- |
| cargo | Cargo.toml | cargo build | cargo test |
| gradle | gradlew plus Gradle settings or build file | ./gradlew --no-daemon assemble | ./gradlew --no-daemon test |
| python | pyproject.toml, setup.py, setup.cfg, requirements.txt or pytest.ini | unavailable | python3 -m unittest discover |

Cargo adds `--locked` when Cargo.lock exists. Gradle requires an executable
wrapper. Python selects `-m pytest` with pytest.ini, otherwise it uses unittest
and starts in tests/ if present. Verify the test count in the output.
When multiple systems match, choose one with `--system cargo`, `--system gradle`
or `--system python`. Use `vl -- test ...` for an ordinary AI prompt.

The default timeout is 600 seconds, adjustable from 1 to 3600. Ctrl+C and
timeouts terminate the task process group and return 130 or 124 respectively.
Detached services can outlive the group. Ordinary completion preserves the
child exit status. Output goes to your terminal. Optional `--record` stores
only timestamp (Unix milliseconds), system, task, exit code and duration as
private .run filenames beside saved sessions. History shows the last 30 entries.

## Repair a failing build or test

Run from a trusted project root. Without `--file`, VictorCLI looks for source
locations in the failed task's output. The first command previews the task
without running it or contacting Ollama.

```bash
vl fix
vl fix --run
vl fix --build --run
vl fix --file src/lib.rs --run --attempts 2
vl fix --file src/client.rs --file src/server.rs --run
victor fix --build --system gradle --file app/src/main/java/example/Main.kt --run
```

1. Type **RUN** to execute the selected test task (or build with `--build`).
   If it succeeds, the command ends without contacting Ollama.
2. On failure, inspect the escaped tail of combined output (up to 3,000 bytes).
   If several workspace files match, select numbers like `1,3` or press Enter to cancel.
   If none match, retry with `--file PATH`. Check the selected path carefully.
   A file mentioned by the compiler or test runner may only be a caller.
   Type **SEND** only if that text and all selected files are safe to
   share with your Ollama server. Logs can include credentials. Each retry
   also includes excerpts from prior failed proposals.
3. Inspect every replacement. Type **APPLY** to checkpoint, write and
   rerun the same command. Reject suggestions that merely weaken tests.
4. A successful rerun keeps the edit. A failed rerun triggers offline rollback
   of the group. A conflicting change stops rollback to protect newer work.
   If rollback stops, inspect the printed checkpoint with `vl undo ID`.

For related changes, repeat `--file` for up to eight distinct files. Each
attempt sends one combined request of at most 64 KiB. The model must provide
one exact replacement per file, in order. If any replacement is invalid,
nothing is written. Review the group together before typing **APPLY**.
Use the single checkpoint ID to undo the group. Publication uses separate
file writes, so avoid concurrent edits.

Default is one proposal. Set `--attempts` from 1 to 3. A repeated failed patch,
missing diagnostics, invalid proposal, cancellation or exit code 124 or higher
stops the loop. The per-run timeout and optional metadata recording work as
described above. The runner executes project code with your account's access.
Checkpoints cannot undo other effects of running that code. A zero exit status
only establishes that the selected command returned success.

### Inspect saved diagnostics offline

```bash
vl diagnose < build.log
```

This reads at most 1 MiB of UTF-8 log input and lists the first reported line
for each matching workspace path. It does not run tasks or call Ollama.
Supported formats include Rust compiler arrows, Python traceback frames,
and common Kotlin and Java path/line diagnostics. Match paths are checked
against the first 20,000 entries of the filtered workspace scan. Paths outside
the workspace, ignored paths and symlinks are excluded. A match identifies
a reported location, not a verified cause or permission to edit. Automatic
repair uses the same matching logic on the final 3,000 bytes and keeps the
selected files fixed throughout retries. Use `vl -- diagnose` for a chat prompt.

## Navigate locally

These commands do not contact Ollama. Git commands require a trusted checkout.

```bash
vl search "AccessibilityService"
victor status
vl diff
vl diff --staged
```

Search matches literal, case-sensitive text under the current directory and
prints path, line number and an excerpt. It uses the planner's source filters,
file and scan limits and stops at 200 matching lines. Status shows the branch
and short Git status. Diff shows unstaged changes by default. These Git views
skip submodules, cap output at 4 MiB and may display sensitive tracked files.

## Save and resume a conversation

Chat stays in memory until you explicitly type `/save NAME` in chat. For
example, after a completed turn type `/save android-debug`, then `/exit`.
From the same directory you can use either executable.

```bash
vl sessions
victor history android-debug
vl resume android-debug
```

Listing and history are offline. Resume selects the saved model and sends
prior context with your next chat message. Save again under a **new name**
to capture later turns. Names accept 1–64 ASCII letters, digits, hyphens
or underscores. Snapshots contain only retained turns (up to eight exchanges
and 128 KiB). Switching models or clearing chat leaves snapshots unchanged.

Files are unencrypted JSON with owner-only permissions under
`$XDG_STATE_HOME/victor/<device>-<inode>/` or
`~/.local/state/victor/<device>-<inode>/`. Treat them as private data.
A moved or recreated working directory can make snapshots unavailable.
Delete the corresponding JSON file to remove a snapshot.

## Stream and cancel replies

Chat streams by default. One-shot prompts, planning and stdin requests stream
when stdout is a terminal. Redirected one-shot output stays buffered so scripts
receive a complete response or a nonzero exit status. Override before the command.

```bash
victor --stream "Explain Kotlin coroutines"
victor --no-stream chat
victor --stream plan --file src/lib.rs "Review error handling"
```

Press **Ctrl+C** during generation to cancel the current request. Chat returns
to the prompt with previous completed turns intact. A cancelled one-shot command
exits with status 130. Already streamed text remains visible. Ctrl+C while idle
exits the CLI. Cancellation closes the client connection. Server-side cleanup
depends on the inference server.

The client accepts up to 1 MiB of answer text, 2 MiB per JSON frame and 16 MiB
of response data. Interrupted, malformed and incomplete turns stay out of history.

## Plan a change

Run from the directory you want to inspect. The offline preview prints the
prompt to stdout and the file list and byte counts to stderr.

```bash
victor plan --preview "Where is model selection handled?"
victor plan --file src/lib.rs "Plan streaming replies and cancellation"
victor plan "Find missing error handling for Ollama requests"
```

By default you must confirm the selection in a terminal. For scripts,
`victor plan --yes "task"` explicitly permits sending the selected context
from that run. Each invocation rescans the directory. Use `victor -- plan ...`
to send an ordinary prompt beginning with the word plan.

The planner ranks paths and opening excerpts by task terms and prioritizes
root AGENTS.md. With `--file`, use a relative path like `src/main.kt`.
Only the requested file and eligible ancestor AGENTS.md files are candidates.
The model receives these conventions as untrusted text. Review the plan yourself.

- At most 24 files, 8 KiB per excerpt, 64 KiB total prompt. Large projects
  stop scanning at 20,000 entries or roughly 32 MiB of eligible content.
- Includes untracked source files. Applies local .gitignore rules and skips
  hidden paths, symlinks, multiply linked files, common output directories,
  unsupported formats, binaries containing NUL bytes and files over 128 KiB.
- Filename filters and private key checks can miss embedded secrets.
  Inspect the preview before sharing code. No automatic edits or execution.


## Review a Git change

Run from a trusted Git checkout. The default review reads the staged snapshot,
including staged deletions. It excludes unstaged edits and untracked files.

```bash
vl review --preview
victor review --staged "Look for regressions in cancellation"
vl review --last-commit --preview
vl review --file src/lib.rs "Check failure handling"
```

- `--preview` prints the prompt without contacting Ollama. Inspect it for
  sensitive text, including deleted lines. A normal review asks for confirmation.
  In scripts, `vl review --yes` sends the current snapshot without prompting.
  Each invocation reads Git again.
- `--last-commit` compares HEAD with its first parent, including merge commits.
  A root commit is compared with an empty tree. Requires Git with
  `--diff-merges=first-parent` support.
- Reviews cover the repository unless you pass `--file` with one literal path
  relative to your current directory. Changed lines include old or new line
  numbers for checking the model's findings. Renames appear as delete/add.
- Only eligible UTF-8 source patches are included. Binary patches, symlinks,
  submodules, mode-only changes and known sensitive paths are excluded. Git
  can track ignored files. Inspect previews even for tracked code.
- A Git result over 4 MiB or serialized patch list over 60,000 bytes fails
  before inference. Narrow large reviews with `--file`.
- Use `victor -- review ...` for an ordinary chat prompt starting with review.
  You can still send arbitrary text with `victor --stdin "Review this diff"`.
  Piped text bypasses source filters and must fit with the prompt in 64 KiB.

## Privacy

The client connects to 127.0.0.1 on port 11434 (override with VICTOR_PORT).
It disables proxies and redirects and excludes names containing “cloud” and
models reporting a remote host or model. This filter cannot verify where the
server actually runs inference. Use a trusted Ollama installation. For strict
local use, set [OLLAMA_NO_CLOUD=1](https://docs.ollama.com/faq) on the **server**
and restart Ollama before sharing private code.

## Builds and packages

CI produces static `victor` and `vl` binaries for x86_64 and ARM64 Linux and
an Android build for Termux, each with `SHA256SUMS`, plus Debian packages
(amd64, arm64) and an Arch package (x86_64). See the
[contributor guide](AGENTS.md#victorcli-behavior-decisions-and-builds) for what each build is tested with.

Debian, Ubuntu or VictorLinux, from a published release or a downloaded CI artifact:

```bash
sudo apt install ./victor-cli_*_amd64.deb
```

Arch, built from this checkout:

```bash
cd packaging/arch && makepkg -si
```

To build a `.deb` yourself, build the static binaries first:

```bash
rustup target add x86_64-unknown-linux-musl
cargo build --locked --release --target x86_64-unknown-linux-musl
packaging/debian/build-deb.sh target/x86_64-unknown-linux-musl/release dist
```

## Development

```bash
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo build --locked
python3 tests/cli.py -v
```

Set `VICTOR_BIN_DIR` to run the suite against another build directory, for
example `target/x86_64-unknown-linux-musl/release`.

The Linux integration suite uses the Python standard library, a pseudo-terminal
and an ephemeral loopback HTTP server. See [the roadmap](ROADMAP.md).

Contributors and coding agents: see [AGENTS.md](AGENTS.md) for project rules, open tasks and the changelog.
