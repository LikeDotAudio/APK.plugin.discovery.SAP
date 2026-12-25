# Development ideas in PLUGIN.SAP

← [Notes and Ideas](INDEX.md) · [Wiki home](../README.md) · [Repo README](../../README.md)

These are directions that the code and its history show. This page holds no to-do list. Roadmap items live only in the monorepo `roadmap.htm`.

## Correlation belongs to the registry

The plugin records that a stream is announced over SAP. The Device Registry joins it with the mDNS record.

## A shared reader

The SAP header parser is in PLUGIN.RAVENNA, so the AES67 announcer and this listener agree.

## A real bench fixture

A test holds the bytes of a real announcement as they arrived on the multicast group.

*Part of APK.audio. MIT Licence.*
