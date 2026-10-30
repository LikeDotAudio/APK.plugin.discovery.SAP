# Smoke test — PLUGIN.SAP

Is `PLUGIN.SAP` deployed? Written by `.apk.scripts/smoke.py` from the module's own shape; what each check means is in that script's header.

← [Wiki home](../README.md)

**✅ PASS** — 2/2 checks, since 2026-10-30 12:50 EDT

| Check | Target | Result | Detail |
|---|---|---|---|
| pushed | [APK.plugin.discovery.SAP](https://github.com/LikeDotAudio/APK.plugin.discovery.SAP.git) | ✅ | HEAD is on origin |
| container | `Plugin-SAP` | ✅ | running, healthy |

Re-run: `python3 .apk.scripts/smoke.py PODS/POD.THICK/PLUGINS/PLUGIN.SAP`

<!-- smoke:sig 36ac8894867b since 2026-10-30 12:50 EDT -->
