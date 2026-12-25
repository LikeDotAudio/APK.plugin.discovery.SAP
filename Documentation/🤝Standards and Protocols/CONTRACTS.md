# PLUGIN.SAP contracts

← [Standards and Protocols](INDEX.md) · [Wiki home](../README.md) · [Repo README](../../README.md)

Every contract that this code keeps. The paths are under `SRC/`.

## MQTT topics

| Topic | Direction | Retained | Payload | Kept by |
|---|---|---|---|---|
| `APK.audio/System/Protocols/sap/Device/{deviceSeg}` | publish | no (QoS 0) | one JSON document | `SRC/src/lib.rs:287` |

`deviceSeg` is the device identity made safe for a topic: the MAC from the ARP table, else the address.

## Document fields

`origin`, `announced_via`, `session_count`, `status`, `last_online`, `online_since`, `device_id`, `presence_topic`, `mac` and `sessions` (`SRC/src/lib.rs:322`). Each session has the SAP header, the parsed stream, the `o=` line, every `a=` line and the SDP.

## Network input

UDP 9875 (`SRC/src/lib.rs:91`). The plugin joins `239.255.255.255`, `224.2.127.254` and `239.195.255.255` on every IPv4 interface (`SRC/src/lib.rs:85`). Standard: RFC 2974 with `application/sdp`.

## Timing

| Item | Value | Kept by |
|---|---|---|
| A session stays in the published document | 60 s after it was last heard | `SRC/src/lib.rs:120` |
| Restate every document | 30 s | `SRC/src/lib.rs:114` |
| A silent session is dropped from memory | 300 s | `SRC/src/lib.rs:106` |
| Receive timeout, also the loop tick | 5 s | `SRC/src/lib.rs:110` |

## Configuration (`config.ini`, `[sap]`)

`raise` = `always-on`, `presence_protocols` = `sap`, `presence_inactive_after_s` 900, `panels_expire_after_s` 120. The group addresses and the port are wire constants in the source.

## Shared runner contracts

The binary is built on `apk-plugin-runner` (the `APK.plugin.SDK` repository). The runner keeps these contracts for this module. The file paths are those of the monorepo engine tree.

| Contract | Value | Kept by |
|---|---|---|
| Broker | `MQTT_HOST`, `MQTT_PORT`, `APK_MQTT_USERNAME`, `APK_MQTT_PASSWORD` | `DISCOVERY.Engine/SRC/RUNNER/src/lib.rs:338`, `DISCOVERY.Engine/SRC/RUNNER/src/session.rs:27` |
| Config, retained | `APK.audio/System/Protocols/sap/config` (`config.ini` as JSON), `/status` = `online`, `/host` on a broker that the bench owns | `DISCOVERY.Engine/SRC/RUNNER/src/wire.rs:181` |
| Last will, retained | `APK.audio/System/Protocols/sap/incoming/state` = `unavailable` | `DISCOVERY.Engine/SRC/RUNNER/src/wire.rs:36` |
| Tick | `APK.audio/System/Protocols/sap/incoming/telemetry` with `uptime_s`, `pid`, `last_tick_age_s` | `DISCOVERY.Engine/SRC/RUNNER/src/wire.rs:68` |
| API description, retained | `APK.audio/System/Protocols/sap/incoming/api`; `APK.audio/System/Protocols/sap/outgoing/api_get` asks for it again | `DISCOVERY.Engine/SRC/RUNNER/src/api.rs:5` |
| Self test | `APK.audio/System/Protocols/sap/outgoing/selftest` and `/outgoing/selftest_run`; the result comes back in `incoming/` | `DISCOVERY.Engine/SRC/RUNNER/src/wire.rs:337` |
| Config override | `APK_PLUGIN_CONFIG` = a `config.ini` file that replaces the compiled-in one | `DISCOVERY.Engine/SRC/RUNNER/src/group.rs:34` |
| Watchdog and stop | `APK_PLUGIN_STALL_SECS` (default 120), `APK_PLUGIN_DRAIN_SECS` (default 8), `APK_POD` | `DISCOVERY.Engine/SRC/RUNNER/src/lib.rs:370` |
| Command line | no argument runs the agent; `--help` and `--version` print and exit | `DISCOVERY.Engine/SRC/RUNNER/src/lib.rs:365` |
| Disable | `enabled = false`: the process idles and reports "disabled in config" | `DISCOVERY.Engine/SRC/RUNNER/src/lib.rs:434` |
| Loopback telemetry | `GET /status` and `GET /telemetry` on `127.0.0.1:8190`; `APK_TELEMETRY_PORT` moves it, `0` turns it off | `agent.toml` `[telemetry]`, `DISCOVERY.Engine/SRC/RUNNER/src/loopback.rs:53` |
| Presence, retained | `APK.audio/Discovery/…/{deviceId}`: the status of each device | `DISCOVERY.Engine/SRC/RUNNER/src/presence/mod.rs:3` |
| Device panels, retained | `APK.audio/System/Gui/Panels/<key>`, built from `gui/manifest.json` and its template | `DISCOVERY.Engine/SRC/RUNNER/src/panels.rs:92` |

## Session object fields

Each entry of `sessions` is keyed by the SDP `s=` name, or `session-<msg_id>`; a repeated name gets ` (#<msg_id>)` (`SRC/src/lib.rs:327`, `:426`).

| Field | Kept by |
|---|---|
| `session`, `origin`, `udp_source`, `msg_id` (4 hex digits), `payload_type` | `SRC/src/lib.rs:459` |
| `format`, `codec`, `sample_rate`, `channels`, `destination`, `rtp_port`, `ptime_ms`, `clock_domain`, `refclk`, `direction` | `SRC/src/lib.rs:465` |
| `sdp_origin` (`username`, `session_id`, `session_version`, `net_type`, `addr_type`, `address`), `attributes`, `online_since`, `sdp` | `SRC/src/lib.rs:353`, `:475` |

`status` is `identified`, `announced_via` is `SAP` (`SRC/src/lib.rs:340`).

## Datagram rules

A session is keyed by (origin, message id). A deletion packet removes it. Encrypted, compressed, undecodable, non-SDP and non-audio packets are ignored (`SRC/src/lib.rs:380`). The ARP table (`/proc/net/arp`) gives the MAC (`SRC/src/lib.rs:245`). The receive buffer is 8192 bytes (`SRC/src/lib.rs:236`). The socket sets `SO_REUSEADDR` and `SO_REUSEPORT` (`SRC/src/lib.rs:152`).

## Panel manifest

`gui/manifest.json`: family `sap`, `tree` `7_Device_Consoles`, `device_depth` 1, `device_document` true, `bim.part` `protocol/sap`.

## Container and build

| Item | Contract | Kept by |
|---|---|---|
| Compose | project `apk-audio`, service `sap`, container `Plugin-SAP`, profile `discovery`, extends `plugin-host` | `Docker/docker-compose.yml` |
| Labels | `audio.apk.raise`, `audio.apk.serves`, `audio.apk.purpose` (with `.what`, `.why`), `audio.apk.endpoint.1` (`udp://239.255.255.255:9875`) | `Docker/docker-compose.yml` |
| From `plugin-host` | host network, all capabilities dropped, read-only root, `/tmp` tmpfs, volumes `apk-audio-logs` on `/logs` and `apk-audio-mac-lookup-cache` on `/var/lib/apkaudio/mac`, healthcheck `apk-plugin-health` | `DISCOVERY.Engine/Docker/plugin-base.yml` |
| Environment from `plugin-host` | `MQTT_HOST` (from `APK_BAREMETAL_MQTT_HOST`, default `127.0.0.1`), `MQTT_PORT` (from `APK_BAREMETAL_MQTT_PORT`, default `1883`), `APK_MQTT_USERNAME`, `APK_MQTT_PASSWORD`, `APK_NODE`, `APK_IMAGE_REV` | `DISCOVERY.Engine/Docker/plugin-base.yml` |
| CI | reusable workflow `APK.plugin.SDK/.github/workflows/plugin-ci.yml@sdk-v2.5` | `.github/workflows/ci.yml` |

## Self-test checks

Names in the report, kept by `SRC/src/self_test.rs`: `landing_spots_build`, `config_section_still_names_this_module`, `a_runt_is_refused`. The exported entry is `self_test_json(depth_word)`.

## Log lines and problem records (shared runner)

| Topic | Retained | Content | Kept by (engine tree) |
|---|---|---|---|
| `APK.audio/System/Log/sap/{level}` | no | contract `LogLine` | `DISCOVERY.Engine/SRC/RUNNER/src/report.rs:5`, `:273` |
| `APK.audio/System/Problems/sap/{key}` | yes, cleared when the fault ends | contract `ProblemRecord` | `DISCOVERY.Engine/SRC/RUNNER/src/report.rs:177`, `:185` |

## Names in the source that are not contracts

The source holds these names. Each one is not a contract, for the reason given.

| Name | File and line | Why |
|---|---|---|
| `APK.audio/System/Protocols/sap/Device/sap_00_1D_C1_50_01_3B` | `SRC/src/lib.rs:647` | test value in unit test code: instance of pattern `APK.audio/System/Protocols/<protocol>/Device/<device path>` |
| `APK.audio/System/Protocols/sap/Device/44_44_44_173` | `SRC/src/lib.rs:657` | test value in unit test code: instance of pattern `APK.audio/System/Protocols/<protocol>/Device/<device path>` |

## Audit coverage

Line-by-line contract audit. Blank lines, punctuation-only lines, comment lines, Rust `use` lines and `#[cfg(test)]` modules were filtered out before reading; their contents are not audited.

Read: `Docker/docker-compose.yml`, `.github/workflows/ci.yml`, `SRC/Cargo.toml`, `SRC/agent.toml`, `SRC/config.ini`, `SRC/gui/manifest.json`, `SRC/src/bin/apk-sap.rs`, `lib.rs`, `self_test.rs`.

Not read: the panel template(s) under `SRC/gui/*/`, `README.md` and other `Documentation/` pages, lock files, pictures, `.gitignore`.

The runner line references under `DISCOVERY.Engine/SRC/RUNNER/` belong to another repository. Only those lines and their neighbours were checked, not that whole source.

*Part of APK.audio. MIT Licence.*
