# PLUGIN.SAP delivery

← [Publishing](INDEX.md) · [Repo README](../../README.md)

## Built and tested

The crate `apkaudio-sap` (`SRC/`) is a member of the plugin workspace
`PODS/POD.THICK/DISCOVERY.Engine/SRC`: `cargo test -p apkaudio-sap` there. The binary `apk-sap` is
compiled with every other plugin into the shared image `apk-plugins:local` by
[`DISCOVERY.Engine/Docker/Dockerfile`](../../../../DISCOVERY.Engine/Docker/Dockerfile) (target
`plugins`; the build context is the APK.audio repo root). This repo has no Dockerfile.

## Shipped

As the container `Plugin-SAP` from [`Docker/docker-compose.yml`](../../Docker/docker-compose.yml):
service `sap`, profile `discovery`, host network (multicast joins on every interface), `extends: plugin-host` in
[`plugin-base.yml`](../../../../DISCOVERY.Engine/Docker/plugin-base.yml) (image, `cap_drop: [ALL]`,
read-only root, broker variables, log and OUI-cache volumes, the runner's healthcheck).
`DISCOVERY.Engine/Docker/docker-compose.yml` `include:`s this file into the compose project
`apk-audio`, so it starts with the other plugins on a node whose role list names `discovery`.

It lands on the node's broker, under `APK.audio/System/Protocols/sap/Device/{deviceId}` (one unretained JSON document per announcing origin, keyed by its MAC-first identity, restated every 30 s) and `APK.audio/Discovery/sap/…` (presence, retained). There is no live URL. The repository
(https://github.com/LikeDotAudio/APK.plugin.discovery.SAP.git) is pushed with every other submodule by `.apk.scripts/deploy_all.py` at the APK.audio
root.

## Not automated

* CI is the SDK's reusable `plugin-ci.yml@sdk-v0.9` (the tag the crate pins) on every push; the monorepo CI builds nothing here, on purpose.
* No release artefact or version: the image is built locally on each node (`up -d --build`).
* It takes the shared SAP / SDP readers from PLUGIN.RAVENNA by git `rev` (`default-features = false`); in the monorepo the engine `[patch]` builds them from that checkout.

## Delivered from the 2026-10-30 audit

PLUGIN.SAP is one plugin (`Plugin-SAP`) in the shared plugin image. Verified with
`cargo test -p apkaudio-sap` in the DISCOVERY.Engine workspace (13 passed; the 7 header tests moved
with the reader to PLUGIN.RAVENNA, where they pass) and
`COMPOSE_PROFILES=discovery docker compose -f Docker/docker-compose.yml config -q`.

- **Device topic and panel keyed by the deviceId, not the origin IP** (#1, finding 4) — `device_topic` builds `…/sap/Device/{sanitize(deviceId)}`, the MAC from ARP first and the address only as the stated fallback, and the IP-keyed id is said gone when the MAC arrives (`sync_origins`); commit 738636c. The panel key is the runner's `sap-<that segment>`, so it follows too; README, `bin/apk-sap.rs` and PRINCIPLES no longer say `sap-<origin>`.
- **Dead GUI key removed** (#2, finding 5) — `"tab": "3_SAP"` deleted from `SRC/gui/manifest.json`; console-tree placement is flat. README says so.
- **One MQTT session constructor** (#3, finding 6) — the hand-built `rumqttc` block is `apk_plugin_runner::session::Session::new("sap", "listen")…spawn_drained()`; the local `say` is `apk_plugin_runner::unkept::say`; `nothing_this_agent_publishes_is_kept` now forbids any direct publish.
- **CI pinned** (#4) — `.github/workflows/ci.yml` → `plugin-ci.yml@sdk-v0.5`. Standalone CI needs the next SDK tag (owner).
- **Shared SAP reader** (the AES67 / RAVENNA duplication item) — `src/sap.rs` deleted; `pub use apkaudio_ravenna::sap` (PLUGIN.SAP's own reader, moved there and extended with `encode` / `msg_id_hash` for AES67). `SAP_PORT` and two of `SAP_GROUPS` are the shared constants. New tests `the_pinned_sdp_reader_still_reads_the_corpus` and `an_announcement_from_the_shared_writer_is_read_here`. `apkaudio-ravenna` re-pinned to the commit carrying the readers, `default-features = false`.
- **Shared plugin volumes** — the copied volume block is `include: ../../../DISCOVERY.Engine/Docker/plugin-volumes.yml`.
- **No deprecation path needed for the old per-session topics** — they were never retained (QoS 0, not kept), so they left the bus when the build that said them stopped; nothing remains to retire.
- **Kept by design: compose `extends` plugin-base.yml and the engine `[patch]` / `members/` link** (finding 7) — the house plugin pattern; reason in PRINCIPLES.md.
- **Shared readers by published tag; standalone build verified** — `apkaudio-ravenna` repinned from `rev = "2695d40…"` to `tag = "ravenna-v0.2.0"` (published by the coordinator); `git archive HEAD | tar -x` + `cargo test` outside the monorepo passes against the GitHub tags, and the workspace `cargo test -p` still passes.
- **SDK repinned to `sdk-v0.7`** (4f9add2) — `SRC/Cargo.toml` takes the runner and contracts, and `.github/workflows/ci.yml` calls `plugin-ci.yml`, at the same tag; it ships `docker/plugin-volumes.yml`, so plugin CI's standalone compose check resolves. Verified 2026-10-31: `git archive HEAD` alone, `cargo test` against GitHub — 13 pass; plugin-ci's compose step reproduced (`plugin-base.yml` + `plugin-volumes.yml` from `sdk-v0.7`, `docker compose config -q`) passes.
- **SDK `sdk-v0.9`** (PLAN-3432.01) — `SRC/Cargo.toml` takes the SDK at `tag = "sdk-v0.9"`; `.github/workflows/ci.yml` calls `plugin-ci.yml@sdk-v0.9`. Verified 2026-10-31: the tree alone (`git archive`, no `.cargo` patch) against GitHub, `cargo test --workspace --locked` in `SRC` — 13 pass; one `apkaudio-contracts` in the lock.

## Delivered 2026-11-11 – 2026-11-12

From this repository's own commits (the commit message is the record):

- pin sdk-v2.4 and the providers re-released on it (ROAD-3731: contracts 2.4.0 published) (`baada9c`)
- ROAD-3731: error/warn prints go through apk_plugin_runner::elog! (3 lines) so they reach System/Log/<token>/<level> (`88ba3b0`)

## Releases
- **Released `2.0.0`, tag `v2.0.0`** (2026-11-01, ROAD-3452, the owner's V2) — on `sdk-v2.0` (contracts 2.0.0); every manifest says 2.0.0; GitHub release `v2.0.0`.
