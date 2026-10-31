# PLUGIN.SAP architecture

How to use it, and how it works inside. The document shape and failure modes are in the
[repo README](../../README.md).

← [Manual and Artifacts](INDEX.md)

## Use

```sh
# from PODS/POD.THICK/DISCOVERY.Engine/SRC (the cargo workspace)
cargo test -p apkaudio-sap
COMPOSE_PROFILES=discovery docker compose -f PODS/POD.THICK/PLUGINS/PLUGIN.SAP/Docker/docker-compose.yml up -d --build
```

`apk-sap` takes no arguments. Subscribe to `APK.audio/System/Protocols/sap/Device/+`: one JSON
document per announcing origin — `origin`, `mac`, `session_count`, `online_since`,
`presence_topic`, and `sessions` (each with the SAP header, the parsed SDP fields, the `o=` line,
every `a=` attribute and the SDP verbatim).

## Entry points

| File | What |
|---|---|
| [`SRC/src/bin/apk-sap.rs`](../../SRC/src/bin/apk-sap.rs) | `apk_plugin_runner::main!(token = "sap", run = [run_listen_agent])` |
| `apkaudio_ravenna::sap` (PLUGIN.RAVENNA `SRC/src/sap.rs`, by git `rev`, `default-features = false`) | the RFC 2974 header: flags, origin, msg id hash, auth data, payload type — the one reader PLUGIN.AES67 shares |
| [`SRC/src/lib.rs`](../../SRC/src/lib.rs) | `bind_listener`, `run_listen_agent`, `handle_datagram`, `reap_expired`, `say_origins`, `sync_origins`, `sap_sighting`, `read_arp` |
| [`SRC/src/self_test.rs`](../../SRC/src/self_test.rs) | the self test the runner serves |
| [`SRC/config.ini`](../../SRC/config.ini) | `[sap]`: `enabled`, display-only group and port, and the presence pair (`presence_inactive_after_s = 900`) |
| [`SRC/gui/`](../../SRC/gui/manifest.json) | the `sap` console family and its panel |

## Data flow

1. `bind_listener` binds UDP 9875 with address/port reuse and joins the three `SAP_GROUPS` on every
   IPv4 interface. The socket read times out every 5 s, which is also the loop's tick.
2. Each turn: `tick()`; the ARP table is re-read at most every 5 s; one datagram is decoded by
   `handle_datagram` into a `Session` keyed `(origin, msg_id)` — or removed on a `T`-flag deletion.
3. `reap_expired` drops sessions silent for 300 s (`SESSION_TIMEOUT`); `sync_origins` reconciles
   presence: every origin with a session is `seen` (keyed by MAC when known), every origin that lost
   its last session is `gone`.
4. `say_origins` groups sessions heard in the last 60 s by origin and says each origin's document
   when it changed, or all of them every 30 s.

The runner owns the retained `config`, `incoming/state`, `incoming/api`, the self test and the
presence tracker.
