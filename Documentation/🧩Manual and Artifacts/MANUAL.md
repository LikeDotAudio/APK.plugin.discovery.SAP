# PLUGIN.SAP operator manual

← [Manual and Artifacts](INDEX.md) · [Wiki home](../README.md) · [Repo README](../../README.md)

This manual is in ASD-STE100 Simplified Technical English.

## Purpose

This plugin listens for SAP announcements. Dante devices in AES67 mode and other AoIP equipment send them. The plugin gives one JSON document for each announcing device. It sends nothing.

## Before you start

- The broker must run on the node.
- The node must be on the audio network.
- The network must pass the SAP multicast groups.

## Start the plugin

1. Open a terminal in the APK.audio monorepo.
2. Start the container:

```sh
COMPOSE_PROFILES=discovery docker compose -f 'PODS/POD.THICK/PLUGINS/PLUGIN.SAP/Docker/docker-compose.yml' up -d --build
```

3. Subscribe to `APK.audio/System/Protocols/sap/Device/+`.

## Screen description

Each announcing device presents its own panel. The panel shows the whole document in one field.

![Shipped SAP panel template](../%F0%9F%93%B8Shots/panel.png)

The picture shows the shipped template with no device. The Touch Panel Builder draws it.

## Operate

1. Read `sessions` to see each announced stream.
2. In a session, read `destination`, `rtp_port`, `format` and `ptime_ms`.
3. Read `sdp` to get the verbatim description.
4. Read `mac` to identify the device. The `origin` field is only its present address.

## Troubleshooting

| Problem | Cause | Action |
|---|---|---|
| No device shows | The switch does not pass the multicast groups | Check IGMP and the VLAN |
| A session disappears after one minute | The device stopped the announcement | Check the stream on the device |
| A device shows with an address as its key | No ARP entry exists yet | Wait, or check that the device is on this segment |
| The container restarts | Port 9875 did not bind | Read the log |

## Limits

- The plugin refuses encrypted and compressed SAP packets.
- The plugin does not claim a video session.
- The documents are not retained.

*Part of APK.audio. MIT Licence.*
