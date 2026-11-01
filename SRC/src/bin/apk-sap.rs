// Part of the APK.audio project — http://APK.audio — made by Anthony Kuzub
// MIT Licence. Free, for everyone, for ever. Full text in LICENSE at the root.
//! `apk-sap` — SAP passive multicast listen as its own container (PLAN-3316.01). Multicast means host networking.

//!
//! `panels = [sap]`: every announcing origin presents its own panel, retained
//! at `APK.audio/System/Gui/Panels/sap-<deviceId segment>` — the same identity
//! its Device topic is keyed by (the MAC from ARP; the address only as the
//! stated fallback), so a DHCP lease change does not move it. The device is its one JSON
//! document (`device_document: true` in gui/manifest.json), shown whole.
//!
//! `manifest = "agent.toml"` (ROAD-3472): the manifest is compiled in, and the
//! runner serves `GET /status` / `GET /telemetry` on 127.0.0.1:8190 — `running`
//! until the first SAP datagram, `serving` after.

apk_plugin_runner::main!(token = "sap", lib = apkaudio_sap, run = [run_listen_agent], panels = [sap], manifest = "agent.toml");
