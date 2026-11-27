# tierwarden

Rust rewrite of an LLM gateway: the CLIProxyAPI engine (protocol translation, credential pools, OAuth CLIs) and the freellmapi
engine (model ranking, per-model quotas, budget, fallback), redesigned for extensibility.

Status: discovery (`specs/discovery`), decisions (`specs/decisions`), and phase F0 under way: the `Legacy` proxy.

## F0: Legacy proxy

`tierwarden` listens on a side port (`127.0.0.1:8318`) and forwards everything to CLIProxyAPI (`127.0.0.1:8317`) untouched
(D01 §A4, D05 §5 P1/P6):

- HTTP and SSE: method, path, headers (case and order) and bodies byte for byte, streamed without buffering. hyper may move
  chunk boundaries; bytes, status and headers are CPA's (no `Date` of its own).
- WebSocket (any `Upgrade`): the handshake is forwarded; on CPA's `101` both sockets are joined with `copy_bidirectional`,
  without parsing frames.
- CPA's responses are never retried. A connection refused or closed before the request is sent (CPA restarting) is retried
  every 250 ms for at most 5 s; then the client gets `503` (or `429`, D01 U7) with `Retry-After: 5` and a JSON error.
  A request that was sent and got no answer is `502`, not retried.

```sh
cargo run --release -p tierwarden -- --listen 127.0.0.1:8318 --upstream 127.0.0.1:8317
cargo run -p tierwarden -- --help   # limit status, Retry-After, retry interval/budget, drain time
```

`--record <DIR>` captures every exchange (G12): one JSON Lines file per exchange in a local directory (0700, files 0600,
refused inside a git work tree), credentials replaced before writing, WebSocket messages decoded passively (mask, fragments,
`permessage-deflate`). The tap never slows the live copy; over its 8 MiB budget a capture is marked incomplete. Captures hold
prompts: never publish them.

Point omp at `:8318`; reverse by pointing it back at `:8317`. `RUST_LOG` sets the log filter (default `info`).

Workspace: `crates/tw-upstream` (Legacy connection to CPA), `crates/tw-http` (accept loop, Legacy executor, tap, drain on
shutdown), `crates/tw-record` (redaction, passive WS decoder, capture files), `crates/tierwarden` (binary). `cargo test --workspace` runs everything against fake upstreams, without network.
