# Tensile Studio (Rust)

Rust rewrite of Tensile Studio: a native egui app, the engine (`tensile-core`) and the CLI (`tensilectl`).
It shares data with the Swift app: `~/.tensile` (skills, memory, tool scripts, permission gate), the Keychain
service `app.tensile.studio.api-keys`, `~/Library/Application Support/TensileStudio/settings.json` and
`<project>/.tensile/runs/*.json`.

```bash
crates/tensile-app/bundle.sh                       # builds dist/Tensile Studio.app (release, ad-hoc signed)
crates/tensile-app/package.sh                      # dist/release drag-into-Applications disk image
open "dist/Tensile Studio.app"
env -u NODE_ENV cargo test --workspace             # engine, Swift-compatibility and CLI tests
"dist/Tensile Studio.app/Contents/MacOS/tensilectl" discover   # same commands as studioctl, plus bench
```

| Crate | What it holds |
| --- | --- |
| `crates/tensile-core` | model (JSON-compatible with Swift), prompts, skills, memory, Keychain, permissions, Rust Anything, file blocks, attachments, shell, run recorder, discovery, CLI adapters (Claude Code, Codex, Gemini CLI, OpenCode, Antigravity, Grok Build, custom), streaming HTTP adapters (OpenAI-compatible, Anthropic, Ollama, Gemini), the tool loop and tools, local servers, connectors (`mcp/`: MCP client, sign-in, catalog and the gateway agents use), workspace, git, dev server, usage |
| `crates/tensile-core/src/exec/grok_bot.rs` | Grok Bot as an agent: a task goes to its routine's webhook, the answer comes back through the Tensile Cloud connector with a one-time code |
| `crates/tensile-core/src/exec/steer.rs`, `codex_live.rs` | Messages to an agent while it works: Claude Code over its input stream, Codex over `codex app-server`, API and local models between two tool calls |
| `crates/tensile-core/src/board.rs` | Linked chats and chats that wait for another one, per project in `.tensile/board.json` |
| `crates/tensile-app` | egui UI: sidebar, composer, threads, explorer, Runs, Changes, Library, Connectors, Settings, permission overlay. `TENSILE_FPS=1` prints redraw rate |
| `crates/tensile-app/src/views/babe.rs`, `slash.rs`, `tasks.rs` | Hungry Babe (the character on the message box), `/` commands, the Tasks sheet |
| `crates/tensilectl` | CLI: discover, run, ask, prompt, tool, skills, serve, quota, runtimes, permissions, git, runs, suggest, bench, mcp (list, tools, call, ask) |

**Install count.** The app sends a random ID, its version and the OS to `tensile.amplfyd.com` at launch and every six
hours while it runs, to count copies in use. Nothing else is sent. Turn it off in Settings > Updates.

Not ported: Apple's on-device model (listed as unavailable), command palette, Guide, pull requests view,
first-run sheet, quota strip, the smarter model picker (uses your default agent), syntax highlighting.
