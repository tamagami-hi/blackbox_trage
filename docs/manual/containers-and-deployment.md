# Containers, deployment and the public site

The image, the volume, the two hosts and the release pipeline. Moved from `README.md` on 2026-09-28; `release_manager/README.md` holds the pipeline's own detail. Deploying is the operator's; an agent never deploys.

## Containers

```sh
docker compose up --build -d
docker compose logs -f
```

The image is a three-stage build: a `node:24` stage builds the console, a
`rust:1.98-slim-bookworm` stage compiles the engine, and the final
`debian:bookworm-slim` layer carries only the binary and `ui/dist`, running as a non-root
user. Both halves are built here and shipped as one image; the VPS never compiles
anything, which matters because it has 1 GB of RAM and cannot link a release build.

`.dockerignore` keeps `.env`, `data/`, `target/`, `ui/node_modules/` and `ui/dist/` out of
the build context, so nothing secret is baked into a layer and no stale console build
shadows the one the image compiles.

The published port comes from `BLACKBOX_HTTP_PORT`, bound to `127.0.0.1` on the host. The
container listens on `0.0.0.0` inside its own network namespace, so the one variable sets
both sides and the port is never reachable from outside the box directly.

State lives in the `engine-data` named volume mounted at `/app/data`: the dated instrument
masters and subscription lists, the session file, the persisted switches, the saved
profiles, the holiday list, the activity journal, and the execution journals with the
Collector's cursors. Use a named volume rather than a bind mount: the container runs as
uid 10001, and a host bind mount would carry the host's ownership and fail to write.

Saved profiles were once written to `BLACKBOX_HOME/profiles.json`, beside the volume
rather than in it, so a recreated container lost them. The engine now keeps them in
`data/profiles.json`, and at startup moves a file left at the old place into `data/` when
`data/` holds none. When both exist it reads `data/` and says the old file is ignored.

`compose.yaml` at the root runs the engine alone, for local use. The deployed stack,
`release_manager/stacks/algo_engine/compose.algo_engine.yml`, runs three services: the
engine, PostgreSQL on an internal network, and Caddy. The `login` browser sidecar was removed on
2026-10-24 (AUTH-3): the deploy's `--remove-orphans` removes its container, and its
`blackbox_login_modules` volume is the operator's to remove.

**CPU, between containers and inside one.** The engine's own threads split into two runtimes, the
background one 10 nicer than trading (see
[running-and-configuration.md](running-and-configuration.md)). That priority only decides who wins
*inside* the engine's own cgroup: under cgroup v2 the kernel shares the CPU between containers by
their weight first, and only then between the threads inside one by priority. So the engine's nice
values never reach PostgreSQL or Caddy. On `algo_engine` at 11:00 IST on
2026-09-29 all four services (the sidecar was one then) sat at CPU weight 100 with the engine using about 55% of one of four
cores, so nothing competed. If the engine should beat the other services, raise **its weight** in
compose (`cpu_shares`) — that is the operator's deploy setting, and there is no measurement asking
for it yet. No capability is needed for any of this: the engine only lowers a thread's priority,
never raises one, and uses no real-time scheduling.

## Deployment

`release_manager/` holds the deployment pipeline. See [`release_manager/README.md`](../../release_manager/README.md).

The same stack runs on two hosts against different broker accounts, and every command
that touches a host needs a selector — there is no default host, and a command without
one fails closed:

| selector | instance | serves |
| --- | --- | --- |
| `--centrum` | `algo_centrum` | `algogon.xyz`, `www`, `console.algogon.xyz` |
| `--centrum2` | `algo_centrum_2` | `console.gtsalgoresearch.online` only |
| `--all` | both, in order | |

```sh
./release_manager/provision.sh --engine --centrum   # once per host
./release_manager/export.sh    --engine --centrum   # build + stage a bundle for that host
./release_manager/deploy.sh    --engine --centrum   # upload + deploy
./release_manager/deploy.sh    --engine --all       # both hosts, in order
./release_manager/status.sh    --engine --centrum   # local vs live, read-only
./release_manager/rollback.sh  --engine --centrum --list
```

A bundle is built for one host, because the edge configuration differs per box even
though the engine image does not. The path contract differs too where the login user does:
`--centrum2` deploys against `paths.centrum2.json` (`/home/rahul/...`), `--centrum` against
`paths.json` (`/home/ubuntu/...`).

Images are built here and shipped as tarballs; the VPS never compiles anything. Every
remote path comes from `release_manager/stacks/algo_engine/paths.json`, which is the sole
path authority.

`.env` on the server is placed and owned by the operator. No script in the pipeline
reads, writes, chmods or removes it.

## Public site

`https://algogon.xyz` is live, served by the stack's Caddy service on `algo_centrum` with
automatic Let's Encrypt TLS. `algo_centrum_2` serves no public page, and `web/` is not
staged into its bundle. Content lives in `web/` and is versioned with the release. It is
static only — no account, position or strategy data is exposed, and nothing is proxied to
the engine. `web/` is the public page; `ui/` is the operator console, which is not
published there. See [`release_manager/README.md`](../../release_manager/README.md).

Deploy to AWS `ap-south-1` (Mumbai). Dhan's infrastructure is in Mumbai, and a US region
adds roughly 200ms round trip, which is longer than the opportunities this strategy is
looking for.
