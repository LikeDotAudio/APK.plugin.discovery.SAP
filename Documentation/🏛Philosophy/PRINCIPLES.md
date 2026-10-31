# Principles PLUGIN.SAP keeps

Each rule is pointed at the code that keeps it; where the code bends one, it says so. Ecosystem
rules live in the root: [Refusal over fabrication](../../../../../../Documentation/%F0%9F%8F%9BPhilosophy/Doctrine/readme.Refusal%20over%20fabrication.md),
[Doctrine](../../../../../../Documentation/%F0%9F%8F%9BPhilosophy/Doctrine/readme.Doctrine.md).

← [Philosophy](INDEX.md) · [Repo README](../../README.md)

| Principle | Kept by |
|---|---|
| **Look, never touch.** Listen only: the agent never transmits a SAP packet (an announcement would put a phantom source in every routing matrix), and it learns an origin's MAC from the host's ARP table rather than by asking. | module doc "Scope", [`SRC/src/lib.rs`](../../SRC/src/lib.rs); `read_arp` (reads `/proc/net/arp`). |
| **Identity is the MAC, never the IP.** SAP carries no serial or MAC, so the origin's MAC from the ARP table is the sighting's serial; a new DHCP lease is the same device, and the same `Device/{deviceId}` topic (`device_topic`). | `sap_sighting`, `SRC/src/lib.rs:774`; tests `identity_is_the_mac_from_the_arp_table`, `a_device_is_one_topic_holding_its_sessions`. |
| **Stopping is the retraction.** One unretained QoS 0 document per origin, said on change and restated every 30 s; a session leaves its document 60 s after it was last heard. Presence is the one retained witness that an origin has gone. | `apk_plugin_runner::unkept::say` (the runner's one QoS 0 / not-retained publish); `RESTATE`, `FRESH` in `SRC/src/lib.rs`; test `nothing_this_agent_publishes_is_kept`. |
| **Refusal over fabrication.** Encrypted or compressed payloads are refused, not guessed; a video session on 9875 is not claimed as audio. | `apkaudio_ravenna::sap::parse` (the shared reader in PLUGIN.RAVENNA); `handle_datagram` (`:370`); test `video_sessions_on_9875_are_not_claimed`. |
| **Hear every scope on every interface.** Three SAP groups, joined on every IPv4 interface; one interface refusing a join does not deafen the rest. | `SAP_GROUPS` (`:81`), `bind_listener` (`:140`). |
| **A wedged loop is an exit.** The listen loop ticks the runner every turn (at least every 5 s), arming the stall watchdog. | `apk_plugin_runner::tick()` in `run_listen_agent` (`:199`). |
| **Two observations are not a duplicate.** A stream seen over both SAP and RAVENNA's mDNS appears under both agents; correlating is the Device Registry's job. The SAP and SDP readers are shared — `apkaudio_ravenna::{sap, sdp}`, the same code PLUGIN.AES67 and PLUGIN.DANTE read with — not copied; SAP re-runs the shared SDP corpus against the rev it pins. | module doc; [`SRC/Cargo.toml`](../../SRC/Cargo.toml); test `the_pinned_sdp_reader_still_reads_the_corpus`. |

## Where the code bends a rule

* **Identity falls back to the address** for an origin the kernel holds no complete ARP entry for
  (not yet resolved, or routed from beyond this segment). The IP-keyed id is said gone and the
  MAC-keyed one seen as soon as the MAC appears (`sync_origins`).

## Kept by design

* **The compose file `extends` `../../../DISCOVERY.Engine/Docker/plugin-base.yml`, and the crate
  builds in the engine workspace through its `[patch]` tables and `SRC/members/` link.** That is
  the house plugin pattern (`.apk.scripts/plugin_standalone.py` docstring): one base service and
  one image for every plugin, so a capability floor or healthcheck change lands on all of them at
  once. Standalone, the crate still builds from its own repository (SDK by tag, RAVENNA by `rev`).
