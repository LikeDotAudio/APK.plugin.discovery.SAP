// Part of the APK.audio project — http://APK.audio — made by Anthony Kuzub
// MIT Licence. Free, for everyone, for ever. Full text in LICENSE at the root.
//! `apkaudio-sap` — SAP/SDP session announcement discovery agent.
//!
//! AES67 standardises how audio is clocked, packetised and transported, but
//! deliberately says nothing about how you *find* a stream. The ecosystem split
//! in two as a result:
//!
//! * **RAVENNA** announces over mDNS/DNS-SD and hands out SDP over RTSP — that
//!   chain is [`apkaudio_ravenna`]'s job.
//! * **Dante in AES67 mode** announces over SAP: no queries, no resolution, no
//!   handshake. The device simply pushes its raw SDP to a well-known multicast
//!   group on UDP 9875 every few seconds, and anything listening builds a
//!   directory for free.
//!
//! This agent is that listener. It is the passive half of discovery, and the
//! two halves overlap on purpose: a node running RAV2SAP, or a modern RAVENNA
//! device with SAP publishing switched on, will appear under *both* agents.
//! That is not a duplicate to be suppressed here — the two topic trees record
//! two different observations ("this stream is announced over mDNS" and "this
//! stream is announced over SAP"), and which announcement mechanisms a stream
//! actually uses is exactly the interop question an engineer standing in front
//! of the rack is trying to answer. Correlating them into one device is the
//! Device Registry's job, not the listener's.
//!
//! # Topics
//!
//! ONE TOPIC PER ANNOUNCING DEVICE, AND ITS PAYLOAD IS ONE JSON OBJECT:
//!
//! ```text
//! APK.audio/System/Protocols/sap/Device/{origin_ip}   ← { origin, …, sessions: { name: {…} } }
//! ```
//!
//! It used to be sixteen topics per session, every one rewritten on every
//! announcement. The device is the node ORIGINATING the announcements, and one
//! node announces many sessions, so its document carries every session it is
//! announcing — each with everything the announcement said: the SAP header, the
//! fields read out of the SDP, the `o=` line broken out, every `a=` attribute,
//! and the SDP itself verbatim.
//!
//! **NONE OF IT IS KEPT.** QoS 0 with the retain flag clear — the one
//! combination MQTT offers that the broker neither stores on the topic nor
//! queues for an absent subscriber nor writes to its persistence file. A SAP
//! announcement is a statement its source repeats for as long as the stream is
//! up; stopping is the retraction.
//!
//! A document is said when it CHANGES and otherwise restated every
//! [`RESTATE`], so a subscriber that connects later has the picture within one
//! restate without a steady announcer producing a message per packet.
//!
//! Presence (`Discovery/sap/{origin}`) belongs to `apk_plugin_runner`, is shared
//! with every other plugin, and is the thing that says an origin has GONE rather
//! than merely gone quiet. Its topic rides INSIDE the document as
//! `presence_topic` rather than as a retained leaf beside it.
//!
//! # Scope
//!
//! Listen only. This agent never transmits a SAP packet: publishing an
//! announcement would insert a phantom source into every routing matrix on the
//! network, which is not something a discovery tool gets to do as a side effect
//! of looking. Nothing here subscribes to RTP either.

// The SAP header and the SDP inside it are read by the shared AoIP readers in
// apkaudio-ravenna (`default-features = false`: the readers only) — the same
// code PLUGIN.AES67 announces and browses with, so a fix reaches both.
pub use apkaudio_ravenna::sap;
use apk_plugin_runner::session::Session as BusSession;
use apk_plugin_runner::unkept::say;
use apkaudio_ravenna::sdp;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::time::{Duration, Instant};
use apkaudio_contracts::device_publish::Sighting;
use apkaudio_contracts::device_record::DeviceRecordStatus;
use apkaudio_contracts::presence;
use apkaudio_contracts::topics::{self, sanitize_segment};

/// Well-known SAP groups, all on port 9875.
///
/// Three, not one, because scope choice is a per-vendor decision: Dante and
/// most AES67 gear use the admin-scoped `239.255.255.255`, the RFC 2974 global
/// group is `224.2.127.254`, and some installs are configured into the
/// organisation-local range. Listening to only one silently misses devices,
/// while a group nobody announces on costs a single unused membership.
const SAP_GROUPS: [Ipv4Addr; 3] = [
    sap::AES67_GROUP,
    sap::GLOBAL_GROUP,
    Ipv4Addr::new(239, 195, 255, 255),
];

const SAP_PORT: u16 = sap::PORT;

/// How long a session survives without being re-announced.
///
/// SAP is periodic push with no goodbye guarantee — a device that is unplugged
/// simply stops talking, and the `T`-flag deletion packet only arrives on a
/// clean shutdown.
///
/// This no longer governs when a stream leaves the bus; nothing is kept, so a
/// stream is gone one announcement interval after it stops announcing. What it
/// still governs is PRESENCE: how long an origin that has fallen silent is
/// allowed to count as present before `sync_origins` calls it gone. RFC 2974
/// suggests ten announcement intervals, and observed AoIP gear announces every
/// 5–30s, so five minutes covers the slowest announcer without flapping a
/// device that merely missed a few packets.
const SESSION_TIMEOUT: Duration = Duration::from_secs(300);

/// Socket read timeout — also the reaper tick, since expiry is checked on the
/// same loop rather than from a second thread holding a lock.
const RECV_TIMEOUT: Duration = Duration::from_secs(5);

/// How often every live device document is said again when nothing changed.
/// Unkept, a document is on the bus only while it keeps being said.
const RESTATE: Duration = Duration::from_secs(30);

/// How recently a session must have been heard to be in its device's document.
/// Two restates: announcers repeat every 5–30s, so a live session is always
/// inside it, and a stopped one is out of the document within a minute rather
/// than lingering for the whole [`SESSION_TIMEOUT`] presence grace.
const FRESH: Duration = Duration::from_secs(60);

/// One announced session, as last heard.
struct Session {
    /// `s=`, or `session-{msg_id}` when the announcer left it blank.
    name: String,
    last_seen: Instant,
    /// Unix seconds this spell of announcing began, carried across every
    /// re-announcement so `online_since` is a constant the session can be
    /// silent about.
    online_since: u64,
    /// Everything the announcement said about this session.
    detail: serde_json::Value,
}


/// Bind the SAP port and join every well-known group on every IPv4 interface.
///
/// Joining per-interface matters here more than in most places: an APK.audio box
/// sits on a control LAN *and* an audio VLAN, and a membership on the default
/// route alone would hear nothing at all from the network that carries the
/// audio. Individual join failures are skipped rather than fatal — one
/// interface refusing multicast should not deafen the agent on the others.
fn bind_listener() -> std::io::Result<UdpSocket> {
    let socket = socket2::Socket::new(
        socket2::Domain::IPV4,
        socket2::Type::DGRAM,
        Some(socket2::Protocol::UDP),
    )?;
    // Dante Controller (or a second APK.audio instance) may already hold 9875.
    // Multicast listeners are meant to coexist; without this, whoever starts
    // second gets EADDRINUSE and the operator concludes SAP "doesn't work".
    socket.set_reuse_address(true)?;
    #[cfg(unix)]
    socket.set_reuse_port(true)?;
    socket.bind(&SocketAddr::from((Ipv4Addr::UNSPECIFIED, SAP_PORT)).into())?;
    socket.set_read_timeout(Some(RECV_TIMEOUT))?;

    let socket: UdpSocket = socket.into();

    let interfaces: Vec<Ipv4Addr> = if_addrs::get_if_addrs()
        .map(|ifaces| {
            ifaces
                .into_iter()
                .filter(|i| !i.is_loopback())
                .filter_map(|i| match i.ip() {
                    IpAddr::V4(v4) => Some(v4),
                    IpAddr::V6(_) => None,
                })
                .collect()
        })
        .unwrap_or_default();

    let mut joined = 0usize;
    for group in SAP_GROUPS {
        // UNSPECIFIED first: on a single-homed host that is the membership that
        // actually works, and it costs nothing on a multi-homed one. Errors are
        // expected here (already-joined, link without multicast) and carry no
        // information worth printing.
        for iface in std::iter::once(Ipv4Addr::UNSPECIFIED).chain(interfaces.iter().copied()) {
            if socket.join_multicast_v4(&group, &iface).is_ok() {
                joined += 1;
            }
        }
    }

    if joined == 0 {
        apk_plugin_runner::elog!(warn, "⚠️  [SAP] bound :{SAP_PORT} but joined no multicast groups — check interfaces");
    } else {
        println!(
            "🔎 [SAP] listening on :{SAP_PORT} — {joined} group memberships across {} interface(s)",
            interfaces.len() + 1
        );
    }
    Ok(socket)
}

/// Blocking listen loop — run on a dedicated thread.
///
/// Restates every announced session's attributes as the announcements arrive,
/// keeping none of them, and forgets a session that is deleted or goes quiet
/// past [`SESSION_TIMEOUT`].
pub fn run_listen_agent(mqtt_host: &str, mqtt_port: u16) {
    // One session constructor for every plugin (credentials, unique client
    // id, broker backoff on the drain thread): apk_plugin_runner::session.
    let mqtt_client = BusSession::new("sap", "listen").to(mqtt_host, mqtt_port).capacity(32).spawn_drained();

    let socket = match bind_listener() {
        Ok(s) => s,
        Err(e) => {
            apk_plugin_runner::elog!(error, "🛑 [SAP] cannot listen on :{SAP_PORT}: {e}");
            apk_plugin_runner::loopback::fatal(format!("cannot listen on UDP {SAP_PORT}: {e}"));
            return;
        }
    };

    // (origin, msg_id) is the session identity RFC 2974 defines, and the only
    // handle a deletion packet is guaranteed to carry.
    let mut sessions: HashMap<(IpAddr, u16), Session> = HashMap::new();
    // The presence side, reconciled from `sessions` after every change.
    //
    // A SAP announcement describes a FLOW, not a box: `sdp::parse` above reads
    // a destination multicast group and a format, and neither is a device. The
    // device is the node ORIGINATING the announcement, and one node announces
    // many sessions — so the registry gets one document per origin, carrying
    // how many sessions it is sourcing. `reported` is which origins this agent
    // has told the presence tracker about, so a reaped one can be said gone.
    let mut reported: BTreeSet<String> = BTreeSet::new();
    // The document last said per origin, so an announcement that changes
    // nothing writes nothing.
    let mut said: HashMap<IpAddr, String> = HashMap::new();
    let mut last_restate = Instant::now();
    // Origin IP → MAC, read off the host's ARP table (identity = MAC, never IP;
    // see `sap_sighting`). Re-read at most once per RECV_TIMEOUT.
    let mut macs: HashMap<IpAddr, String> = HashMap::new();
    let mut last_arp: Option<Instant> = None;
    let mut buf = [0u8; 8192];

    loop {
        // THE STALL WATCHDOG. The loop turns at least every RECV_TIMEOUT even
        // on a silent network, so a loop that wedges without returning is now
        // an exit the container restarts (APK_PLUGIN_STALL_SECS).
        apk_plugin_runner::tick();
        if last_arp.map_or(true, |t| t.elapsed() >= RECV_TIMEOUT) {
            last_arp = Some(Instant::now());
            macs = read_arp();
        }
        match socket.recv_from(&mut buf) {
            Ok((len, from)) => {
                // TRAFFIC, counted for the loopback telemetry (ROAD-3472): the
                // one fact that moves this agent from `running` to `serving`.
                // Every datagram on the SAP port counts, parseable or not —
                // something announced on the wire this agent is listening to.
                apk_plugin_runner::loopback::packet_received();
                handle_datagram(&buf[..len], from, &mut sessions);
                sync_origins(&sessions, &macs, &mut reported);
            }
            Err(ref e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) => {}
            Err(e) => {
                apk_plugin_runner::elog!(error, "🛑 [SAP] receive failed: {e}");
                apk_plugin_runner::loopback::fatal(format!("receive failed: {e}"));
                return;
            }
        }
        reap_expired(&mut sessions);
        sync_origins(&sessions, &macs, &mut reported);
        let restate = last_restate.elapsed() >= RESTATE;
        if restate {
            last_restate = Instant::now();
        }
        say_origins(&mqtt_client, &sessions, &macs, &mut said, restate);
    }
}

/// The one topic an origin is said on, `…/sap/Device/{deviceId}`. No leaf
/// below it: the payload is the device.
///
/// KEYED BY IDENTITY, NEVER BY IP (RP-12): the segment is the contract's
/// `device_id` for the origin's sighting — the MAC from the ARP table when the
/// kernel has one, the address only as the stated fallback `sap_sighting`
/// documents — made topic-safe. The IP rides in the document's `origin` field.
/// Built by the contract's `protocols` builder, not spelled here (RP-07);
/// `sanitize_segment` output is always a segment, so the refusal is unreachable.
fn device_topic(device_id: &str) -> String {
    topics::protocols("sap", &["Device", &sanitize_segment(device_id)])
        .expect("a sanitized device id is always a topic segment")
}

/// Say each origin's document if it changed — or every one when `restate`.
/// An origin with no sessions left is simply not said again.
fn say_origins(
    mqtt_client: &rumqttc::Client,
    sessions: &HashMap<(IpAddr, u16), Session>,
    macs: &HashMap<IpAddr, String>,
    said: &mut HashMap<IpAddr, String>,
    restate: bool,
) {
    let mut by_origin: BTreeMap<IpAddr, Vec<&Session>> = BTreeMap::new();
    for ((origin, _), session) in sessions {
        if session.last_seen.elapsed() <= FRESH {
            by_origin.entry(*origin).or_default().push(session);
        }
    }
    said.retain(|origin, _| by_origin.contains_key(origin));

    for (origin, mut live) in by_origin {
        live.sort_by(|a, b| a.name.cmp(&b.name));
        let mac = macs.get(&origin).map(String::as_str);
        let document = origin_document(origin, mac, &live).to_string();
        if restate || said.get(&origin) != Some(&document) {
            let id = sap_sighting(origin, live.len(), mac).device_id();
            say(mqtt_client, device_topic(&id), document.clone());
            said.insert(origin, document);
        }
    }
}

/// One announcing device and every session it is announcing, as one object.
fn origin_document(origin: IpAddr, mac: Option<&str>, live: &[&Session]) -> serde_json::Value {
    let mut sessions = serde_json::Map::new();
    for session in live {
        // Two sessions may share a name; the second keeps its msg id so
        // neither overwrites the other.
        let mut key = session.name.clone();
        if sessions.contains_key(&key) {
            let id = session.detail["msg_id"].as_str().unwrap_or("?");
            key = format!("{key} (#{id})");
        }
        sessions.insert(key, session.detail.clone());
    }
    let online_since = live.iter().map(|s| s.online_since).min().unwrap_or(0);
    serde_json::json!({
        "origin": origin.to_string(),
        // From the host's ARP table, not from SAP — null until the kernel has
        // a complete entry for the origin (a routed origin never has one).
        "mac": mac,
        "announced_via": "SAP",
        "session_count": live.len(),
        "status": "identified",
        // `-1` while the origin is announcing — see `apkaudio_contracts::presence`.
        "last_online": presence::ONLINE_NOW,
        "online_since": online_since,
        "device_id": sap_sighting(origin, live.len(), mac).device_id(),
        "presence_topic": sap_sighting(origin, live.len(), mac).topic().ok(),
        "sessions": sessions,
    })
}

/// The SDP's `o=` line broken into its six RFC 4566 fields.
fn sdp_origin(sdp: &str) -> serde_json::Value {
    let Some(line) = sdp.lines().find_map(|l| l.trim().strip_prefix("o=")) else {
        return serde_json::Value::Null;
    };
    let f: Vec<&str> = line.split_whitespace().collect();
    let at = |i: usize| f.get(i).copied().unwrap_or("");
    serde_json::json!({
        "username": at(0),
        "session_id": at(1),
        "session_version": at(2),
        "net_type": at(3),
        "addr_type": at(4),
        "address": at(5),
    })
}

/// Every `a=` line, in order, as written. The parsed fields above read a few
/// of these; the rest (framecount, mediaclk, sync-time, source-filter, …) are
/// still what the device said.
fn sdp_attributes(sdp: &str) -> Vec<String> {
    sdp.lines()
        .filter_map(|l| l.trim().strip_prefix("a="))
        .map(str::to_string)
        .collect()
}

/// Decode one datagram and publish or clear the session it describes.
fn handle_datagram(
    datagram: &[u8],
    from: SocketAddr,
    sessions: &mut HashMap<(IpAddr, u16), Session>,
) {
    let packet = match sap::parse(datagram) {
        Ok(p) => p,
        Err(sap::SapError::Encrypted) => {
            println!("   🔒 [SAP] encrypted announcement from {from} — cannot read, ignoring");
            return;
        }
        Err(sap::SapError::Compressed) => {
            println!("   🗜️  [SAP] compressed announcement from {from} — no decompressor, ignoring");
            return;
        }
        Err(e) => {
            println!("   ⚠️  [SAP] undecodable packet from {from}: {e:?}");
            return;
        }
    };

    if !packet.is_sdp() {
        return; // Somebody else's payload type on the same port.
    }

    let key = (packet.origin, packet.msg_id);

    if packet.is_delete {
        // A deletion names the session by hash, not by name, so we can only
        // drop what we ourselves filed under that hash. Dropping the row is
        // the whole retraction: nothing was kept, so there is nothing to
        // delete on the broker — the attributes stop being restated and the
        // session is off the bus by the next announcement interval.
        if let Some(session) = sessions.remove(&key) {
            println!("   👋 [SAP] session deleted: {} @ {}", session.name, packet.origin);
        }
        return;
    }

    let stream = sdp::parse(&packet.payload);
    if !stream.is_audio {
        // SAP carries video and data sessions too. Filing one as an AES67
        // stream would be a guess dressed as a discovery.
        return;
    }

    let session_name = if stream.session.is_empty() {
        // `s=` is mandatory in SDP but not universally honoured; fall back to
        // the message id so the stream is still visible rather than dropped.
        format!("session-{:04X}", packet.msg_id)
    } else {
        stream.session.clone()
    };

    let now_secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    // First announcement of this spell sets the stamp; every one after it
    // reuses it. `reap_expired` drops the session, so a stream that comes back
    // after a silence gets a new spell rather than resuming the old one.
    let previous = sessions.get(&key);
    let online_since = previous.map(|s| s.online_since).unwrap_or(now_secs);

    // SAP re-announces every few seconds; only log a session the first time it
    // is seen, or the console becomes unreadable within a minute.
    if previous.is_none() {
        println!(
            "   ✅ [SAP] {} / {} — {} -> {}:{}",
            packet.origin,
            session_name,
            stream.format_summary(),
            stream.destination,
            stream.rtp_port
        );
    }

    // Everything the announcement said. No `last_seen` or packet count here:
    // a field that moves on every packet would make every packet a change.
    let detail = serde_json::json!({
        "session": session_name,
        "origin": packet.origin.to_string(),
        "udp_source": from.to_string(),
        "msg_id": format!("{:04X}", packet.msg_id),
        "payload_type": if packet.payload_type.is_empty() { "application/sdp" } else { packet.payload_type.as_str() },
        "format": stream.format_summary(),
        "codec": stream.codec,
        "sample_rate": stream.sample_rate,
        "channels": stream.channels,
        "destination": stream.destination,
        "rtp_port": stream.rtp_port,
        "ptime_ms": stream.ptime_ms,
        "clock_domain": stream.clock_domain,
        "refclk": stream.refclk,
        "direction": stream.direction,
        "sdp_origin": sdp_origin(&packet.payload),
        "attributes": sdp_attributes(&packet.payload),
        "online_since": online_since,
        "sdp": packet.payload,
    });

    sessions.insert(
        key,
        Session { name: session_name, last_seen: Instant::now(), online_since, detail },
    );
}

/// Drop sessions that have stopped announcing.
///
/// No longer publishes anything: an unkept attribute retracts itself by not
/// being restated, so this exists to keep `sessions` honest — and `sessions`
/// is what `sync_origins` reads to decide which origins are still present.
fn reap_expired(sessions: &mut HashMap<(IpAddr, u16), Session>) {
    let now = Instant::now();
    let expired: Vec<(IpAddr, u16)> = sessions
        .iter()
        .filter(|(_, s)| now.duration_since(s.last_seen) > SESSION_TIMEOUT)
        .map(|(k, _)| *k)
        .collect();

    for key in expired {
        if let Some(session) = sessions.remove(&key) {
            println!(
                "   ⌛ [SAP] {} @ {} stopped announcing — dropped",
                session.name, key.0
            );
        }
    }
}

#[cfg(test)]
mod tests {
    /// The manifest the binary compiles in parses, declares the loopback port
    /// and lists every key of config.ini's [sap] as read (ROAD-3472).
    #[test]
    fn the_compiled_in_manifest_parses_and_reads_every_config_key() {
        let manifest = apkaudio_contracts::embedded_manifest!().expect("agent.toml parses");
        assert_eq!(manifest.name, "sap");
        assert_eq!(manifest.telemetry_port, 8190);
        let config = apk_plugin_runner::ini_to_json(include_str!("../config.ini"));
        let keys: Vec<&str> = config["sap"].as_object().unwrap().keys().map(String::as_str).collect();
        assert_eq!(manifest.unread_config_keys(keys), Some(0), "a [sap] key nothing reads");
    }

    use super::*;

    /// The unkept policy, enforced rather than merely documented.
    ///
    /// Every publish in this agent goes through `apk_plugin_runner::unkept::say`,
    /// the single place the QoS and retain flags are chosen (QoS 0, not retained). Every OTHER agent in this
    /// tree publishes retained at QoS 1, so reaching for the client directly
    /// is the natural thing for a later edit to do — and one such call would
    /// put a SAP announcement back into the broker's store, where it keeps answering
    /// after the thing it describes is off the network. That is the exact
    /// failure this module exists to prevent, so it is checked at the source
    /// rather than left to review.
    ///
    /// The needles are assembled at runtime: spelled out literally they would
    /// appear in this test and match themselves.
    #[test]
    fn nothing_this_agent_publishes_is_kept() {
        let source = include_str!("lib.rs");
        let call = format!(".{}(", "publish");
        assert_eq!(
            source.matches(&call).count(),
            0,
            "every publish must go through apk_plugin_runner::unkept::say; found a direct client call"
        );
        assert!(source.contains(&format!("unkept::{}", "say")), "say is the runner's unkept QoS 0 / not-retained publish");

        for kept in [format!("At{}Once", "Least"), format!("Exactly{}", "Once")] {
            assert!(
                !source.contains(&kept),
                "{kept} would queue this agent's messages for absent subscribers"
            );
        }
    }

    /// The shared SDP corpus, run here against the rev this crate pins: an
    /// announcement the readers would read differently fails in SAP's own CI,
    /// not on the bench.
    #[test]
    fn the_pinned_sdp_reader_still_reads_the_corpus() {
        for case in sdp::corpus() {
            let s = sdp::parse(case.sdp);
            assert_eq!((s.format_summary().as_str(), s.session.as_str()), (case.summary, case.session), "{}", case.name);
            assert_eq!(s.destination, case.destination, "{}", case.name);
        }
    }

    /// What PLUGIN.AES67 announces with the shared writer, this listener reads.
    #[test]
    fn an_announcement_from_the_shared_writer_is_read_here() {
        let sdp_text = sdp::corpus().into_iter().find(|c| c.name == "dante-aes67.sdp").unwrap().sdp;
        let origin = Ipv4Addr::new(10, 0, 0, 5);
        let packet = sap::parse(&sap::encode(false, sap::msg_id_hash(sdp_text), origin, sdp_text)).unwrap();
        assert!(packet.is_sdp() && !packet.is_delete);
        assert_eq!(packet.origin, IpAddr::V4(origin));
        assert_eq!(sdp::parse(&packet.payload).format_summary(), "L24 48000Hz 8ch");
    }

    #[test]
    fn sanitize_segment_neutralises_topic_metacharacters() {
        assert_eq!(sanitize_segment("Dante Out 1-2"), "Dante_Out_1-2");
        assert_eq!(sanitize_segment("a/b+c#d"), "a_b_c_d");
        // Dotted-quad origins become underscore-separated topic levels.
        assert_eq!(sanitize_segment("44.44.44.12"), "44_44_44_12");
        // A blank session name must never collapse the topic path by a level.
        assert_eq!(sanitize_segment("   "), "_");
    }

    /// Captured verbatim off the bench network from 44.44.44.173, byte for
    /// byte as it arrived on 239.255.255.255:9875.
    ///
    /// This is the same physical node `apkaudio-ravenna`'s tests reach over
    /// RTSP — it announces the identical session both ways. That overlap is
    /// the whole reason both agents exist, and it is why this fixture is kept
    /// as raw bytes rather than a tidied-up reconstruction: if a vendor's
    /// header layout ever stops matching what we parse, this test is the thing
    /// that notices.
    const BENCH_ANNOUNCEMENT: &[u8] = b"\x20\x00\x00\x07\x2c\x2c\x2c\xadapplication/sdp\x00\
v=0\r\n\
o=- 6 0 IN IP4 44.44.44.173\r\n\
s=Digital inputs 1-2 (42-04-BA)\r\n\
c=IN IP4 239.5.44.173/1\r\n\
t=0 0\r\n\
a=clock-domain:PTPv2 0\r\n\
m=audio 5004 RTP/AVP 98\r\n\
a=rtpmap:98 L24/48000/2\r\n\
a=recvonly\r\n\
a=framecount:48\r\n\
a=sync-time:0\r\n\
a=ptime:1\r\n\
a=ts-refclk:ptp=IEEE1588-2008:00-07-F5-FF-FE-00-54-72:0\r\n\
a=mediaclk:direct=0\r\n";

    #[test]
    fn decodes_a_real_announcement_off_the_bench() {
        let packet = sap::parse(BENCH_ANNOUNCEMENT).unwrap();
        assert!(!packet.is_delete && packet.is_sdp());
        assert_eq!(packet.origin, "44.44.44.173".parse::<IpAddr>().unwrap());
        assert_eq!(packet.msg_id, 7);

        let stream = sdp::parse(&packet.payload);
        assert!(stream.is_audio);
        assert_eq!(stream.session, "Digital inputs 1-2 (42-04-BA)");
        assert_eq!(stream.destination, "239.5.44.173");
        assert_eq!(stream.rtp_port, 5004);
        assert_eq!(stream.format_summary(), "L24 48000Hz 2ch");
        assert_eq!(stream.clock_domain, "PTPv2 0");
        assert_eq!(stream.direction, "recvonly");

        // Everything the SDP said beyond the parsed fields survives.
        let origin = sdp_origin(&packet.payload);
        assert_eq!(origin["session_id"], "6");
        assert_eq!(origin["address"], "44.44.44.173");
        let attributes = sdp_attributes(&packet.payload);
        assert!(attributes.contains(&"framecount:48".to_string()));
        assert!(attributes.contains(&"mediaclk:direct=0".to_string()));
    }

    /// One topic per announcing device, sessions inside it.
    #[test]
    fn a_device_is_one_topic_holding_its_sessions() {
        // Keyed by the contract identity, not the IP: the MAC once ARP has it.
        let origin: IpAddr = "44.44.44.173".parse().unwrap();
        let by_mac = sap_sighting(origin, 1, Some("00:1D:C1:50:01:3B")).device_id();
        assert_eq!(device_topic(&by_mac), "APK.audio/System/Protocols/sap/Device/sap_00_1D_C1_50_01_3B");
        assert_eq!(
            device_topic(&by_mac),
            topics::protocols("sap", &["Device", &sanitize_segment(&by_mac)]).unwrap()
        );
        // A new DHCP lease is the same topic.
        let moved = sap_sighting("44.44.44.200".parse().unwrap(), 2, Some("00:1D:C1:50:01:3B")).device_id();
        assert_eq!(device_topic(&moved), device_topic(&by_mac));
        // The bare origin IP is never the key on its own.
        let fallback = sap_sighting(origin, 1, None).device_id();
        assert_ne!(device_topic(&fallback), "APK.audio/System/Protocols/sap/Device/44_44_44_173");

        let mut sessions = HashMap::new();
        for (msg_id, _) in [(7u16, ()), (8, ())] {
            let from: SocketAddr = "44.44.44.173:9875".parse().unwrap();
            let mut datagram = BENCH_ANNOUNCEMENT.to_vec();
            datagram[3] = msg_id as u8;
            handle_datagram(&datagram, from, &mut sessions);
        }
        let live: Vec<&Session> = sessions.values().collect();
        let doc = origin_document(origin, None, &live);
        assert_eq!(doc["origin"], "44.44.44.173", "the IP is a field, not the key");
        assert_eq!(doc["session_count"], 2);
        let names: Vec<&String> = doc["sessions"].as_object().unwrap().keys().collect();
        assert_eq!(names.len(), 2, "same-named sessions must not overwrite each other");
        let one = &doc["sessions"]["Digital inputs 1-2 (42-04-BA)"];
        assert_eq!(one["destination"], "239.5.44.173");
        assert_eq!(one["origin"], "44.44.44.173");
        assert!(one["sdp"].as_str().unwrap().starts_with("v=0"));
    }

    /// The end-to-end shape for a Dante-style announcement, which differs from
    /// the bench capture above in payload-type handling and scope.
    #[test]
    fn a_dante_aes67_announcement_becomes_a_stream() {
        let mut packet = vec![0x20, 0x00, 0x12, 0x34, 44, 44, 44, 12];
        packet.extend_from_slice(b"application/sdp\0");
        packet.extend_from_slice(
            b"v=0\r\n\
o=- 1423986 1423986 IN IP4 44.44.44.12\r\n\
s=DanteDesk : 2\r\n\
c=IN IP4 239.69.12.34/32\r\n\
t=0 0\r\n\
a=clock-domain:PTPv2 0\r\n\
m=audio 5004 RTP/AVP 96\r\n\
a=rtpmap:96 L24/48000/2\r\n\
a=sendonly\r\n\
a=ptime:1\r\n\
a=ts-refclk:ptp=IEEE1588-2008:00-1D-C1-FF-FE-50-01-3B:0\r\n\
a=mediaclk:direct=0\r\n",
        );

        let parsed = sap::parse(&packet).unwrap();
        assert!(parsed.is_sdp() && !parsed.is_delete);

        let stream = sdp::parse(&parsed.payload);
        assert!(stream.is_audio);
        assert_eq!(stream.session, "DanteDesk : 2");
        assert_eq!(stream.destination, "239.69.12.34"); // /32 TTL suffix stripped
        assert_eq!(stream.rtp_port, 5004);
        assert_eq!(stream.format_summary(), "L24 48000Hz 2ch");
        assert_eq!(stream.direction, "sendonly");

        // And the topic segment that colon-and-space name lands on.
        assert_eq!(sanitize_segment(&stream.session), "DanteDesk___2");
    }

    /// Identity is the MAC once the ARP table has one; the IP only stands in.
    #[test]
    fn identity_is_the_mac_from_the_arp_table() {
        let arp = "IP address       HW type     Flags       HW address            Mask     Device\n\
44.44.44.173     0x1         0x2         00:1d:c1:50:01:3b     *        eno1\n\
44.44.44.99      0x1         0x0         00:00:00:00:00:00     *        eno1\n";
        let macs = parse_arp(arp);
        let origin: IpAddr = "44.44.44.173".parse().unwrap();
        assert_eq!(macs.get(&origin).map(String::as_str), Some("00:1D:C1:50:01:3B"));
        assert!(!macs.contains_key(&"44.44.44.99".parse::<IpAddr>().unwrap()), "incomplete entry is not a neighbour");

        let by_mac = sap_sighting(origin, 1, macs.get(&origin).map(String::as_str));
        let moved = sap_sighting("44.44.44.200".parse().unwrap(), 3, Some("00:1D:C1:50:01:3B"));
        assert_eq!(by_mac.device_id(), moved.device_id(), "a new DHCP lease is the same device");
        assert_ne!(by_mac.device_id(), sap_sighting(origin, 1, None).device_id());
    }

    /// SAP is not audio-only. A video session on 9875 must not be filed as an
    /// AES67 stream just because it arrived on the audio-discovery port.
    #[test]
    fn video_sessions_on_9875_are_not_claimed() {
        let mut packet = vec![0x20, 0x00, 0x00, 0x09, 10, 0, 0, 7];
        packet.extend_from_slice(b"v=0\r\ns=Camera 3\r\nm=video 5006 RTP/AVP 96\r\n");
        let parsed = sap::parse(&packet).unwrap();
        assert!(!sdp::parse(&parsed.payload).is_audio);
    }
}

/// Bring presence into line with the sessions currently live. PLAN-3318.01.
///
/// Reconciled rather than published inline, because a SAP device's document
/// carries how many sessions it is sourcing — a number that changes when a
/// session is REAPED as much as when one arrives, and a reap has no packet to
/// hang a publish off. Reconciling from `sessions` means both paths are one
/// path, and neither can leave the registry disagreeing with the bench.
///
/// Cheap to call on every datagram: `presence::seen` writes nothing for an
/// origin that is already active, so a bench announcing steadily publishes
/// nothing at all. An origin whose last session is reaped is `gone` — inactive
/// since the reap, retained, rather than a deleted topic that forgets it was
/// ever there.
fn sync_origins(
    sessions: &HashMap<(IpAddr, u16), Session>,
    macs: &HashMap<IpAddr, String>,
    reported: &mut BTreeSet<String>,
) {
    let mut live: BTreeMap<IpAddr, usize> = BTreeMap::new();
    for (origin, _) in sessions.keys() {
        *live.entry(*origin).or_insert(0) += 1;
    }

    // No detail prefix: it would write a RETAINED `{device}/presence_topic`
    // leaf. The link rides inside the device document instead.
    let mut live_ids: BTreeSet<String> = BTreeSet::new();
    for (origin, count) in &live {
        let sighting = sap_sighting(*origin, *count, macs.get(origin).map(String::as_str));
        apk_plugin_runner::presence::seen(&sighting, None);
        live_ids.insert(sighting.device_id());
    }

    for stale in reported.difference(&live_ids).cloned().collect::<Vec<_>>() {
        println!("   👋 [SAP] {stale} has no sessions left — inactive");
        apk_plugin_runner::presence::gone(&stale);
    }
    *reported = live_ids;
}

/// One announcing node, as a presence sighting.
///
/// IDENTITY IS THE MAC, NEVER THE IP (the root rule: identity = serial/MAC).
/// SAP itself carries no serial, no MAC, no model and no name for the node —
/// `o=` is an address and `s=` names the SESSION, not the box — so the MAC is
/// read passively off the host's ARP table (`read_arp`) and goes in as the
/// serial, which `device_id` prefers. Only when the kernel holds no complete
/// entry for the origin (not yet resolved, or a routed origin beyond this
/// segment) does the address stand in — a stated fallback, not the rule; the
/// IP-keyed id is said gone and the MAC-keyed one seen the moment the MAC
/// arrives. Nothing is transmitted to learn it: this agent never touches.
/// The class is "Audio Interface", which `element.rs::KEYWORDS` reads as
/// source+destination.
///
/// `count` does not reach `deviceId` — identity comes from the address alone —
/// and it rides in `notes`, which presence does not count as a change, so a
/// session arriving or being reaped on a live origin is not a write.
fn sap_sighting(origin: IpAddr, count: usize, mac: Option<&str>) -> Sighting {
    let sighting = Sighting::new("sap", &origin.to_string())
        .class("Audio Interface")
        .made_by("-", "SAP announcer")
        .notes(&format!("announcing {count} AES67 session(s)"))
        .status(DeviceRecordStatus::Discovered);
    match mac {
        Some(mac) => sighting.serial(mac),
        None => sighting,
    }
}

/// The host's IPv4 neighbour table, `IP → MAC`. The container runs in the
/// host's network namespace, so `/proc/net/arp` is the host's. Unreadable is
/// empty: identity then falls back to the address, as `sap_sighting` says.
fn read_arp() -> HashMap<IpAddr, String> {
    std::fs::read_to_string("/proc/net/arp").map(|c| parse_arp(&c)).unwrap_or_default()
}

/// Parse `/proc/net/arp`. Complete entries only (flag `0x2`): an incomplete
/// one is this host asking, not a neighbour answering.
fn parse_arp(content: &str) -> HashMap<IpAddr, String> {
    content
        .lines()
        .skip(1)
        .filter_map(|line| {
            let f: Vec<&str> = line.split_whitespace().collect();
            let (ip, flags, mac) = (f.first()?, f.get(2)?, f.get(3)?);
            let flags = u32::from_str_radix(flags.trim_start_matches("0x"), 16).ok()?;
            if flags & 0x2 == 0 || *mac == "00:00:00:00:00:00" {
                return None;
            }
            Some((ip.parse().ok()?, mac.to_uppercase()))
        })
        .collect()
}

/// This crate's own self test — what it can prove about itself with nothing
/// plugged in. Reached from the bus through `outgoing/selftest_run`; see
/// `apkaudio_contracts::self_test` for the two inputs and the withdrawal the
/// first of them performs. PLAN-459.01.
pub mod self_test;
