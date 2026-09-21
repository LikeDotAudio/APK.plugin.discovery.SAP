# APK:plugin:SAP

SAP passive multicast listener, one container.

| | |
|---|---|
| **Recipe** | `Docker/docker-compose.yml` — no Dockerfile: it runs a binary from the shared plugin image built by `APK:discovery` |
| **Source** | `SRC/` (this repository — https://github.com/LikeDotAudio/APK.plugin.discovery.SAP.git) — bin `apk-sap`; built by the shared plugin image |
| **Profile** | `discovery` |
| **Talks to** | the broker only |
| **Publishing** | **announcements are not kept** — QoS 0, retain clear, restated on every announcement |

Was a thread in `workers/discovery.rs`. Moved into its own container by PLAN-3316.01.

## The announcement vanishes after the fact

SAP is periodic push: a device repeats its SDP to a multicast group every few
seconds for as long as the stream is up, and an unplugged device simply stops —
the `T`-flag deletion packet only arrives on a clean shutdown. Mirroring that
into a **retained** topic turned a statement with an expiry into one without,
and left the bus asserting a stream that had been switched off.

So the `Device/{origin}/{session}/{key}` topics now go out at **QoS 0 with the
retain flag clear**: the broker does not store them on the topic, does not queue
them for an absent subscriber and does not write them to its persistence file.
**Stopping is the retraction.** Every attribute is restated on every
announcement, because a value the broker is not holding and the source does not
repeat is a value no later subscriber can ever see.

| | |
|---|---|
| A fresh subscriber | has the stream after one announcement interval (5–30s on observed AoIP gear) |
| A stream that stops | is off the bus within one interval; no ghost row, nothing to clear |
| A live subscriber | (`Manager.py` on `System/Protocols/+/Device/#`) sees every announcement as before |

`SESSION_TIMEOUT` (300s) no longer governs when a stream leaves the bus — nothing
is kept, so that happens on its own. It now governs **presence** only: how long a
silent origin counts as present before `sync_origins` calls it gone.

Presence at `Discovery/sap/{origin}` stays retained. It belongs to
`apk-plugin-runner`, is shared with every plugin, and is the thing that says an
origin has *gone* rather than merely gone quiet.

`lib.rs::nothing_this_agent_publishes_is_kept` enforces this at the source: one
publish call in the crate, and it is `say`.

---

*© 2026 — Written & Maintained by Anthony P. Kuzub. MIT Licence.*
