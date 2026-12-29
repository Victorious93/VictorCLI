# VictorCLI

A terminal coding assistant by Victorious. The `victor` binary uses the
`victor_core` Rust library for Ollama model discovery and chat.

## Start on Linux

Install stable Rust with Cargo and run [Ollama](https://ollama.com/) with a
local chat model installed. From the repository root run

```bash
cargo install --locked --path .
victor models list
victor --model qwen3:8b "Explain Rust ownership in three lines"
export VICTOR_MODEL=qwen3:8b
victor
```

Replace `qwen3:8b` with a name from the list. The flag overrides the environment.
If exactly one eligible model exists, selection is automatic. Use `/clear` to
forget the current conversation or `/exit` to quit. Responses print when complete.
The session retains up to eight complete exchanges within 128 KiB in memory.

## Review a change

Inspect what you plan to send, then pipe it explicitly.

```bash
git diff --cached --no-ext-diff --no-textconv | victor --stdin "Review this staged diff for regressions and missing tests"
```

The combined prompt and UTF-8 input must fit in 64 KiB. VictorCLI does
not scan the working tree, edit files, execute model suggestions or save chat
history. Shell history and the inference server have their own retention settings.

## Privacy

The client connects to 127.0.0.1 on port 11434 (override with VICTOR_PORT).
It disables proxies and redirects and excludes names containing “cloud” and
models reporting a remote host or model. This filter cannot verify where the
server actually runs inference. Use a trusted Ollama installation. For strict
local use, set [OLLAMA_NO_CLOUD=1](https://docs.ollama.com/faq) on the **server**
and restart Ollama before sharing private code.

## Development

```bash
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo build --locked
python3 tests/cli.py -v
```

The Linux integration suite uses the Python standard library, a pseudo-terminal
and an ephemeral loopback HTTP server. See [the roadmap](ROADMAP.md).
