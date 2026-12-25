# The character of PLUGIN.SAP

← [Philosophy](INDEX.md) · [Wiki home](../README.md) · [Repo README](../../README.md)

## What it cares about

It cares that the bus says only what the network says now. It also cares that a discovery tool does not add a phantom source to a router.

## Its voice

"Listen only. This agent never transmits a SAP packet" (`SRC/src/lib.rs:58`). And: "stopping is the retraction" (`SRC/src/lib.rs:45`).

## Odd choices, and the scars behind them

- **Three groups, not one.** Equipment uses different groups, and listening to one misses devices (`SRC/src/lib.rs:83`).
- **Sixteen topics became one document.** Each session was once sixteen topics, all written again on each announcement (`SRC/src/lib.rs:34`).
- **Two observations are not a duplicate.** A stream that both SAP and RAVENNA announce shows in both trees (`SRC/src/lib.rs:19`).
- **The identity comes from the ARP table**, because SAP has no serial, MAC or model (`read_arp` in `src/lib.rs`).

*Part of APK.audio. MIT Licence.*
