# APK:plugin:SAP

SAP passive multicast listener, one container.

| | |
|---|---|
| **Recipe** | `Docker/docker-compose.yml` — no Dockerfile: it runs a binary from the shared plugin image built by `APK:plugins:Build` |
| **Source** | `SRC/` (this repository — https://github.com/LikeDotAudio/APK.plugin.discovery.SAP.git) — bin `apk-sap`; built by the shared plugin image |
| **Profile** | `discovery` |
| **Talks to** | the broker only |

Was a thread in `workers/discovery.rs`. Moved into its own container by PLAN-3316.01.

---

*© 2026 — Written & Maintained by Anthony P. Kuzub. MIT Licence.*
