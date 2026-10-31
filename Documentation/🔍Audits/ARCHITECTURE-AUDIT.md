# 🔍 Architecture audit — PLUGIN.SAP (2026-10-30)

Audited against the APK.audio multi-repo architecture standard: coupling, boundaries, duplication, contracts.
← [Audits](INDEX.md) · Improvements: [🛣Roadmap/IMPROVEMENTS.md](../%F0%9F%9B%A3Roadmap/IMPROVEMENTS.md)

## Bounded context
Passive SAP (RFC 2974) listener: hears the SDP that Dante-in-AES67-mode and other AoIP gear push to UDP 9875 and says one JSON document per announcing origin on the bus. Rust crate `apkaudio-sap` (~1.2 k lines: `lib.rs` 794, `sap.rs` 241, `self_test.rs` 172, `bin/apk-sap.rs` 10), one container `Plugin-SAP`. Sampled: all source, `Cargo.toml`, `config.ini`, `gui/`, compose, CI.

## Context map
| Talks to | How (topic / endpoint / file / import) | Relationship |
|---|---|---|
| APK.plugin.SDK (`apk-plugin-runner`, `apkaudio-contracts`) | git dep, `tag = "sdk-v0.5"`; `main!` macro, `broker_auth`, `broker_backoff`, `presence`, `Sighting` | Conformist to a versioned SDK (good) |
| PLUGIN RAVENNA (`apkaudio-ravenna`) | git dep pinned `rev = 55ff760…`; `apkaudio_ravenna::sdp` parser | Shared Kernel (SDP parser), versioned |
| Bus consumers (Device Registry, OS) | `APK.audio/System/Protocols/sap/Device/{origin}` (QoS 0, not retained); `APK.audio/Discovery/sap/{deviceId}` (retained presence); panels `APK.audio/System/Gui/Panels/sap-<origin>`; `…/sap/config` (retained) | Published Language |
| DISCOVERY.Engine | compose `extends: ../../../DISCOVERY.Engine/Docker/plugin-base.yml`; workspace member; shared plugin image | Customer of the base service, by relative path |
| DATABASE.volume.Log-STORAGE | `apk-audio-logs` bind to `${APKAUDIO_REPO}/Documentation/LOGS` (identical declaration) | shared volume |
| AES67 senders on the wire | UDP 9875 on `239.255.255.255`, `224.2.127.254`, `239.195.255.255` | vendor protocol behind `sap.rs` |

## Scorecard
| Category | Score (0–3) | Finding |
|---|---|---|
| Coupling & Cohesion | 3 | SDK by tag, the shared readers by `rev` with `default-features = false` (no agent pulled in). Compose `extends` and the engine workspace are the house pattern, kept by design (PRINCIPLES.md). |
| Boundary Integrity | 3 | SAP header and SDP via the shared `apkaudio_ravenna::{sap, sdp}`; `origin_document()` builds a purpose-made payload; Device topic and panel keyed by the MAC-first `deviceId`. |
| Duplication Control | 3 | No local SAP/SDP parser; session from `apk_plugin_runner::session`, publish from `unkept::say`. |
| Testing & Contracts | 3 | Payload-shape, bench fixture, MAC identity, unkept-policy source test, the shared SDP corpus re-run against the pinned rev, a writer→reader round trip; CI via `plugin-ci.yml@sdk-v0.5`. |
| Change management | 2 | SDK and CI pinned to `sdk-v0.5`; standalone builds wait on the owner pushing PLUGIN.RAVENNA and the next SDK tag. |
Score key: 3 meets the standard · 2 minor gaps · 1 significant gaps · 0 absent / violated.

## Findings
1. **Good — the runner owns the plumbing.** `src/bin/apk-sap.rs` is one line, `apk_plugin_runner::main!(token = "sap", …, panels = [sap])`; config, will, telemetry, self test, `incoming/api`, presence, the MQTT session and the unkept publish come from the SDK.
2. **Good — a contract enforced in source.** `nothing_this_agent_publishes_is_kept` refuses any direct `.publish(` and requires `unkept::say`, so a later edit cannot quietly make SAP sightings retained.
3. **Good — no copy of SAP or SDP parsing.** `apkaudio_ravenna::{sap, sdp}` — the readers PLUGIN.AES67 and PLUGIN.DANTE use too.
4. **Good — config is honest.** `SRC/config.ini` carries only keys something reads and explains why groups/port are wire constants (now the shared reader's `sap::PORT`, `AES67_GROUP`, `GLOBAL_GROUP`).
5. **Needs owner — standalone build.** The re-pinned `apkaudio-ravenna` rev and the runner's `session`/`unkept` reach a standalone build (and `plugin-ci`) only once PLUGIN.RAVENNA is pushed and the next SDK tag is published; in the monorepo the engine `[patch]` builds them today.

Delivered items are recorded in [🌍Publishing/DELIVERY.md](../%F0%9F%8C%8DPublishing/DELIVERY.md#delivered-from-the-2026-10-30-audit).
