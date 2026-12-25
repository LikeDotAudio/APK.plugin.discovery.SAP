# APK:plugin:SAP

**Documentation:** [Manual](Documentation/%F0%9F%A7%A9Manual%20and%20Artifacts/MANUAL.md) · [Contracts](Documentation/%F0%9F%A4%9DStandards%20and%20Protocols/CONTRACTS.md) · [Character](Documentation/%F0%9F%8F%9BPhilosophy/CHARACTER.md) · [Development ideas](Documentation/%F0%9F%92%A1Notes%20and%20Ideas/DEVELOPMENT-IDEAS.md)

SAP passive multicast listener, one container. It hears the SDP that Dante (in
AES67 mode) and other AoIP gear pushes to the SAP groups on UDP 9875, and says
one JSON document per announcing device on the bus. It never transmits.

**Wiki:** [Documentation/README.md](Documentation/README.md) — principles, architecture and delivery, each checked against the code.

| | |
|---|---|
| **Recipe** | `Docker/docker-compose.yml` — no Dockerfile: the service `extends` `plugin-host` in `PODS/POD.THICK/DISCOVERY.Engine/Docker/plugin-base.yml` and runs the `apk-sap` binary from the shared plugin image that `DISCOVERY.Engine/Docker/Dockerfile` builds |
| **Container** | `Plugin-SAP`, compose project `apk-audio`, profile `discovery`, host networking (multicast) |
| **Source** | `SRC/` (this repository — https://github.com/LikeDotAudio/APK.plugin.discovery.SAP.git) — crate `apkaudio-sap`, bin `apk-sap` (`SRC/src/bin/apk-sap.rs`), a member of the `DISCOVERY.Engine/SRC` cargo workspace |
| **Listens on** | UDP 9875, joined to `239.255.255.255`, `224.2.127.254` and `239.195.255.255` on every IPv4 interface (`SAP_GROUPS` in `SRC/src/lib.rs`) |
| **Talks to** | the broker only (`MQTT_HOST` / `MQTT_PORT`) |
| **Publishing** | one JSON document per announcing device — **not kept**: QoS 0, retain clear, said on change + every 30 s |
| **GUI** | `SRC/gui/manifest.json` files the `sap` family in the `7_Device_Consoles` tree (placement there is flat: no family tab is read, so none is declared); the panel is `SRC/gui/sap/sap.json`. `apk-sap.rs` names `panels = [sap]`: each announcing origin's document (`device_depth: 1`, `device_document: true`) is shown whole in its own panel, retained at `APK.audio/System/Gui/Panels/sap-<deviceId segment>` (the MAC from ARP; the address only as the stated fallback — the key its Device topic uses), emptied when the document's `last_online` reads offline or after `panels_expire_after_s` (120 s) of silence |

Was a thread in `workers/discovery.rs`. Moved into its own container by PLAN-3316.01.

## Run, build, test

```bash
# Alone:
COMPOSE_PROFILES=discovery docker compose -f 'PODS/POD.THICK/PLUGINS/PLUGIN.SAP/Docker/docker-compose.yml' up -d --build
# Normally with the other plugins, by node role:
COMPOSE_PROFILES=discovery,l2 docker compose -f 'PODS/POD.THICK/DISCOVERY.Engine/Docker/docker-compose.yml' up -d

# Tests (from PODS/POD.THICK/DISCOVERY.Engine/SRC, the workspace root):
cargo test -p apkaudio-sap
```

`apk-sap` is `apk_plugin_runner::main!(token = "sap", …, run = [run_listen_agent])`.
The runner (`DISCOVERY.Engine/SRC/RUNNER`) owns the broker session, the retained
config, the last will, telemetry, self test and presence; this crate owns only
the listener.

## What it puts on the bus

| Topic | Kept? | Who writes it |
|---|---|---|
| `APK.audio/System/Protocols/sap/Device/{deviceSeg}` | no — QoS 0, retain clear | `say_origins` in `SRC/src/lib.rs` |
| `APK.audio/Discovery/sap/{deviceId}` — presence (lastOnline / lastOffline / lastDiscovered) | retained | `apk-plugin-runner::presence`, fed by `sync_origins` |
| `APK.audio/System/Protocols/sap/config`, `/status`, `/incoming/api`, `/incoming/state` (last will), `/incoming/telemetry`, `/outgoing/selftest[_run]` | per the runner | `apk-plugin-runner` |

`{deviceSeg}` is the origin's contract identity (`sap_sighting(..).device_id()`:
the MAC from the host's ARP table when the kernel has one, the address only as
the stated fallback) made topic-safe by `apkaudio_contracts::topics::sanitize_segment`,
e.g. `sap_00_1D_C1_50_01_3B`, and built by `topics::protocols("sap", ["Device", …])`.
Never the bare IP: a new DHCP lease is the same topic. The IP is the document's
`origin` field.

## The announcement vanishes after the fact

SAP is periodic push: a device repeats its SDP to a multicast group every few
seconds for as long as the stream is up, and an unplugged device simply stops —
the `T`-flag deletion packet only arrives on a clean shutdown. Mirroring that
into a **retained** topic turned a statement with an expiry into one without,
and left the bus asserting a stream that had been switched off.

So each announcing device is **one topic holding one JSON document**:

```
APK.audio/System/Protocols/sap/Device/{deviceSeg}
{ origin, announced_via, session_count, status, last_online, online_since,
  device_id, presence_topic,
  sessions: { "<session name>": { session, origin, udp_source, msg_id,
      payload_type, format, codec, sample_rate, channels, destination,
      rtp_port, ptime_ms, clock_domain, refclk, direction,
      sdp_origin: { username, session_id, session_version, net_type,
                    addr_type, address },
      attributes: [ every a= line ], online_since, sdp: "<verbatim>" } } }
```

Everything the announcement said is in there: the SAP header, the parsed
stream, the `o=` line broken out, every `a=` attribute, and the SDP verbatim.
It used to be sixteen topics per session, all rewritten on every announcement.

It goes out at **QoS 0 with the retain flag clear**: the broker does not store
it, does not queue it and does not persist it. **Stopping is the retraction.**

| | |
|---|---|
| An announcement that changes nothing | writes nothing |
| A session added, changed or deleted | re-says the device's document at once |
| A fresh subscriber | has the device within the 30 s restate (`RESTATE`) |
| A device whose last session is gone | is not said again; nothing to clear |

A session is in its device's document only while it has been heard in the last
**60 s** (`FRESH`), so a stopped stream is gone within a minute.
`SESSION_TIMEOUT` (300 s) governs **presence** only: how long a silent origin
counts as present before `sync_origins` calls it gone.

There is no retained `presence_topic` leaf under the device any more: the link
rides inside the document. Presence itself (`Discovery/sap/{origin}`) belongs to
`apk-plugin-runner` and is shared with every plugin.

`lib.rs::nothing_this_agent_publishes_is_kept` enforces this at the source: one
publish call in the crate, and it is `say`.

## Config

`SRC/config.ini` is compiled into the binary (`include_str!`) and published
retained by the runner; `APK_PLUGIN_CONFIG=<file>` overrides it.

| Key | Read by |
|---|---|
| `presence_protocols = sap`, `presence_inactive_after_s = 900` | `apk-plugin-runner::presence::settings_from_config` |
| `panels_expire_after_s = 120` | `apk-plugin-runner` (panels). The SAP groups and port are wire constants in `SRC/src/lib.rs`, not keys |

## When something goes wrong

- A packet that is not usable SAP — wrong version, encrypted (`E`), compressed
  (`C`), or a payload that is not `application/sdp` audio — is refused by
  `apkaudio_ravenna::sap` (the shared reader) / `handle_datagram` and skipped; the loop carries on.
- One interface refusing a multicast join is skipped (`bind_listener`); the
  others still listen.
- The broker going away is paced by `apkaudio_contracts::broker_backoff` on its
  own thread; the listener keeps receiving.
- Failing to bind :9875, or a hard receive error, returns from
  `run_listen_agent`; the runner exits the process non-zero (70) and Docker
  restarts the container. The listener calls `apk_plugin_runner::tick()` on
  every turn of its loop (at least every 5 s, the receive timeout), so a loop
  that wedges without returning is a stall exit (75) after
  `APK_PLUGIN_STALL_SECS` (default 120).

## Philosophy

- **Look, never touch.** Listen only — the agent never transmits a SAP packet,
  because an announcement would insert a phantom source into every routing
  matrix on the network (`SRC/src/lib.rs` module doc, "Scope"; `SRC/Cargo.toml`
  "Passive multicast listen only").
- **Stopping is the retraction.** A periodic statement is mirrored unkept, so
  the bus cannot outlive the source (`say` publishes `QoS::AtMostOnce`,
  retain `false`; guarded by the test `nothing_this_agent_publishes_is_kept`).
  The one retained thing is presence, which is what says an origin has *gone*.
- **Refusal over fabrication.** Encrypted or compressed payloads are refused,
  not guessed at (`apkaudio_ravenna::sap`, the shared reader); a video session on 9875 is not claimed as
  audio (test `video_sessions_on_9875_are_not_claimed`).
- **Say on change, restate on a clock.** An unchanged announcement writes
  nothing; every live document is restated every 30 s for late subscribers
  (`say_origins`, `RESTATE`).
- **Two observations are not a duplicate.** A stream seen over both SAP and
  RAVENNA's mDNS appears under both agents; correlating them is the Device
  Registry's job (`SRC/src/lib.rs` module doc). The SDP parser itself is shared
  with `apkaudio-ravenna`, not copied (`SRC/Cargo.toml`).
- **One process, one restart domain.** The container is the restart unit; an
  agent that returns is an exit, and Docker restarts it
  (`DISCOVERY.Engine/SRC/RUNNER/src/lib.rs`).
- **Identity is the MAC, never the IP.** SAP carries no serial, MAC or model,
  so the origin's MAC is read passively from the host's ARP table
  (`read_arp`, `/proc/net/arp`) and becomes the sighting's serial
  (`sap_sighting`); the document carries it as `mac`. Only an origin the
  kernel holds no complete entry for (not yet resolved, or routed from beyond
  this segment) is keyed by its address until the MAC arrives — nothing is
  transmitted to learn it.

## Plans

Plans live only in `Documentation/🛣Roadmap/roadmap.htm` at the root of APK.audio.

---

*© 2026 — Written & Maintained by Anthony P. Kuzub. MIT Licence.*

<!-- wiki:smoke -->
**Smoke test** — ✅ PASS 2/2 since 2026-10-30 12:51 EDT — [results](Documentation/%F0%9F%A7%A9Manual%20and%20Artifacts/SMOKE.md)
<!-- /wiki:smoke -->
