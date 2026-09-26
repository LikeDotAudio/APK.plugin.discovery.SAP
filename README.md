# APK:plugin:SAP

SAP passive multicast listener, one container.

| | |
|---|---|
| **Recipe** | `Docker/docker-compose.yml` — no Dockerfile: it runs a binary from the shared plugin image built by `APK:discovery` |
| **Source** | `SRC/` (this repository — https://github.com/LikeDotAudio/APK.plugin.discovery.SAP.git) — bin `apk-sap`; built by the shared plugin image |
| **Profile** | `discovery` |
| **Talks to** | the broker only |
| **Publishing** | one JSON document per announcing device — **not kept**: QoS 0, retain clear, said on change + every 30s |

Was a thread in `workers/discovery.rs`. Moved into its own container by PLAN-3316.01.

## The announcement vanishes after the fact

SAP is periodic push: a device repeats its SDP to a multicast group every few
seconds for as long as the stream is up, and an unplugged device simply stops —
the `T`-flag deletion packet only arrives on a clean shutdown. Mirroring that
into a **retained** topic turned a statement with an expiry into one without,
and left the bus asserting a stream that had been switched off.

So each announcing device is **one topic holding one JSON document**:

```
APK.audio/System/Protocols/sap/Device/{origin_ip}
{ origin, announced_via, session_count, status, last_online, online_since,
  presence_topic,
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
| A fresh subscriber | has the device within the 30s restate |
| A device whose last session is gone | is not said again; nothing to clear |

A session is in its device's document only while it has been heard in the last
**60s** (`FRESH`), so a stopped stream is gone within a minute.
`SESSION_TIMEOUT` (300s) governs **presence** only: how long a silent origin
counts as present before `sync_origins` calls it gone.

There is no retained `presence_topic` leaf under the device any more: the link
rides inside the document. Presence itself (`Discovery/sap/{origin}`) belongs to
`apk-plugin-runner` and is shared with every plugin.

`lib.rs::nothing_this_agent_publishes_is_kept` enforces this at the source: one
publish call in the crate, and it is `say`.

---

*© 2026 — Written & Maintained by Anthony P. Kuzub. MIT Licence.*
