# PLUGIN.SAP delivery

← [Publishing](INDEX.md) · [Repo README](../../README.md)

## Built and tested

The crate `apkaudio-sap` (`SRC/`) is a member of the plugin workspace
`PODS/POD.THICK/DISCOVERY.Engine/SRC`: `cargo test -p apkaudio-sap` there. The binary `apk-sap` is
compiled with every other plugin into the shared image `apk-plugins:local` by
[`DISCOVERY.Engine/Docker/Dockerfile`](../../../../DISCOVERY.Engine/Docker/Dockerfile) (target
`plugins`; the build context is the APK.audio repo root). This repo has no Dockerfile.

## Shipped

As the container `Plugin-SAP` from [`Docker/docker-compose.yml`](../../Docker/docker-compose.yml):
service `sap`, profile `discovery`, host network (multicast joins on every interface), `extends: plugin-host` in
[`plugin-base.yml`](../../../../DISCOVERY.Engine/Docker/plugin-base.yml) (image, `cap_drop: [ALL]`,
read-only root, broker variables, log and OUI-cache volumes, the runner's healthcheck).
`DISCOVERY.Engine/Docker/docker-compose.yml` `include:`s this file into the compose project
`apk-audio`, so it starts with the other plugins on a node whose role list names `discovery`.

It lands on the node's broker, under `APK.audio/System/Protocols/sap/Device/{deviceId}` (one unretained JSON document per announcing origin, keyed by its MAC-first identity, restated every 30 s) and `APK.audio/Discovery/sap/…` (presence, retained). There is no live URL. The repository
(https://github.com/LikeDotAudio/APK.plugin.discovery.SAP.git) is pushed with every other submodule by `.apk.scripts/deploy_all.py` at the APK.audio
root.

## Not automated

* No CI builds or tests it; the tests run by hand in the workspace.
* No release artefact or version: the image is built locally on each node (`up -d --build`).
* It depends on `PLUGIN.RAVENNA/SRC` by path for the SDP parser; the two are built together only in the plugin workspace and image.
