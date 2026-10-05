# release_manager

Deployment pipeline for the `algo_engine` stack. One algo per repository, so this
folder deploys exactly one thing — and is copied verbatim into the next algo's
repo, where only `stacks/` needs retargeting.

## Three stages, strictly separated

```
export.sh          BUILD   this computer   builds the image, stages a bundle
deploy.sh          SHIP    this computer   uploads it, invokes the remote script
<stack>_deploy.sh  RUN     the VPS         every docker command lives here
```

`deploy.sh` runs **no** docker command against the VPS. Every container operation
happens in the VPS-native script, which is the one thing holding the lock. That
is a hard requirement, not a style preference: it keeps a single place
responsible for the live system.

`export.sh` is the only script that advances the version. No script here writes
to git.

## Two boxes, one stack

The same stack runs on two EC2 instances against different broker accounts:

| keyword | instance | serves | account |
| --- | --- | --- | --- |
| `--centrum` | `algo_centrum` | `algogon.xyz` | primary |
| `--centrum2` | `algo_centrum_2` | `console.gtsalgoresearch.online` | secondary |
| `--all` | both, in order | | |

`--one`/`--primary` and `--two`/`--secondary` are accepted as synonyms.

**There is no default host.** `BB_SSH_ALIAS` used to default to `algo_engine`,
which was harmless with one box and became a way to ship to the wrong live
account the moment there were two. Every command that touches a VPS now requires
a selector and fails closed without one. Setting `BB_SSH_ALIAS` yourself still
works for a box outside the table, and the output says so.

`lib/hosts.sh` is the host registry, and owns host identity the way `lib/stacks.sh`
owns stack identity: ids, selectors, the ssh alias, and nothing else. Adding a
third box is an edit to that table and to `~/.ssh/config`.

`--all` re-invokes the entry point once per host rather than looping inside it,
so each box gets its own preconditions, its own confirmation and its own exit
status. The first failure stops the rest — a bundle that could not reach one live
box should not be pushed to the other unexamined.

### A bundle is built for one host

`export.sh` takes a host too, because the public edge differs per box even though
the engine image does not:

| | `--centrum` | `--centrum2` |
| --- | --- | --- |
| edge config | `Caddyfile.centrum` | `Caddyfile.centrum2` |
| hostnames served | apex, `www`, `console.algogon.xyz` | `console.gtsalgoresearch.online` only |
| `web/` staged | yes — it serves the apex page | **no** |

`gtsalgoresearch.online`'s apex is a different EC2 running an unrelated
application, so the second box owns exactly one hostname and serves no static
site. Staging `web/` into its bundle would put files on a live box that nothing
routes to, and the web rsync's `--delete` would keep them in step forever.

Each box therefore gets its own bundle directory, named after the box so the two
are siblings on disk rather than nested:

```
release_manager/build/
  algo_engine/      <- --centrum
  algo_engine_2/    <- --centrum2
```

Each manifest records its `host` and `edge`, and `deploy.sh` refuses a bundle
whose host does not match the target. That check matters because `--bundle` makes it reachable by
hand: centrum's edge on centrum2 would be a Caddyfile claiming `algogon.xyz`, a
name that resolves elsewhere and would never get a certificate.

The cost is a second build to ship one commit to both boxes. What it buys is a
bundle whose contents are exactly what lands.

### The `/dhan/*` exception

Dhan's servers call the OAuth consent callback and the order postback, and they
cannot authenticate, so those paths must not sit behind Access.

- On **centrum** they live on the public apex, which is why that box splits by
  hostname.
- On **centrum2** there is no public hostname to put them on, so they sit on the
  console host and the exception is made at Cloudflare: a **second Access
  application scoped to `console.gtsalgoresearch.online/dhan` with a Bypass
  (Everyone) policy**. Access matches the most specific path, so `/dhan/*` is
  admitted while everything else stays behind Google.

Without that bypass the second account can never complete consent, and the
symptom is a flow that hangs rather than an error.

Each box also needs its **own Cloudflare Origin CA pair** at `origin.pem` /
`origin.key`, issued from its own zone. They are operator-placed, never shipped,
and the deploy refuses to start if either is not a regular file.

## Usage

```sh
./release_manager/provision.sh --engine --centrum2   # once per host: create the tree
./release_manager/export.sh    --engine --centrum2   # build + stage a bundle for that host
./release_manager/deploy.sh    --engine --centrum2   # upload + deploy
./release_manager/deploy.sh    --engine --all        # both boxes, in order
./release_manager/status.sh    --engine --centrum    # local vs live, read-only
./release_manager/rollback.sh  --engine --centrum --list
```

`deploy.sh --engine <host> --ship-only` uploads without deploying, which is the
safe way to stage a release ahead of a market open.

Both hosts are reached by an alias in `~/.ssh/config`, which is what the registry resolves to.
The login user is part of a box's paths, so a box whose user is not `ubuntu` has a path contract
of its own: `stacks/algo_engine/paths.centrum2.json` is `paths.json` with `/home/rahul` for
`/home/ubuntu`, named by the `paths` attribute in `lib/hosts.sh` and chosen by
`stack_paths_file` from the selected host. The bundle carries whichever it was exported with as
`paths.json`, and `deploy.sh` checks it against that host's tracked file. Edit the two together:
they differ in the home directory only.

```
Host algo_engine_2
    HostName 20.244.53.244
    User rahul
    IdentityFile ~/.ssh/rahul_key.pem
```

`algo_engine_2` is an Azure VM in Central India, 33 to 43 ms from Dhan's hosts on 2026-10-05.

## paths.json is the only path authority

`stacks/algo_engine/paths.json` owns every path a deployment touches. No script
derives a remote path; each is read from the contract after validation, so a path
change is an edit to that one file.

`lib/stacks.sh` owns identity only — ids, image naming, container prefix,
retention — and deliberately owns no paths.

The contract is triple-bound before any upload. The bundle's copy must validate
as this stack's contract, match the digest its own manifest recorded at export
time, and be byte-identical to the tracked file. A contract edited after export
fails closed on your laptop rather than halfway through a deploy.

## .env is yours alone

Nothing here reads its contents, writes it, changes its mode, or removes it.
`deploy.sh` excludes it from rsync and runs without `--delete`, so it can be
neither overwritten nor removed. The deploy checks only that it *exists*, because
otherwise the container just crash-loops. Only Docker reads it, via `env_file`,
at container start.

`stacks/algo_engine/.env.example` is reference material and is never copied over
`.env`.

## Integrity

Images are saved with `gzip -n` so identical input yields an identical archive and
the checksum means something across rebuilds. Checksums are verified three times:
locally before upload, remotely after upload via `sha256sum -c`, and again inside
the VPS script on arrival.

## Health gating

The engine has no HTTP surface yet, so `health.mode` is `container`: the gate
asserts the container is still running after a settle window with no restarts,
and that a log pattern appeared. When an HTTP endpoint exists, set
`health.mode: "http"` and `health.http_url` in the contract — no code changes.

A failed gate triggers an automatic image-level rollback. That is safe only
because the engine owns no database; the data volume, holding the session token
and dated instrument masters, is never touched by a deploy or a rollback.

## The public edge

`algogon.xyz` is served by Caddy, running as a second service in the same stack.
Static files only: the engine has no HTTP surface, and nothing about the account,
positions or strategy reaches the page.

- content lives in `web/` at the repo root and is **versioned with the release** —
  it travels in the bundle and is covered by the same checksum manifest
- `stacks/algo_engine/Caddyfile` configures the edge, validated by `caddy validate`
- TLS is automatic via Let's Encrypt; certificates persist in the `caddy-data`
  volume so a redeploy never re-issues and cannot trip a rate limit
- `www` redirects to the apex; HTTP redirects to HTTPS
- the web rsync is the one place `--delete` is used, scoped to the directory this
  pipeline wholly owns, so a file removed from the repo stops being served

Caddy is a pinned upstream image pulled on the VPS, so it is not in the bundle and
is not versioned with the engine — only the content it serves is.

`compose.algo_engine.yml` also publishes `127.0.0.1:8080`, serving the same root.
That is loopback-only and lets the box verify its own edge without DNS, TLS, or an
open port, which is what `bb_check_web` probes after a deploy. A web failure is a
warning, never a deploy failure: the engine is the critical service and must not be
rolled back because a static page is down.

DNS is Namecheap BasicDNS pointing straight at the origin. If it is ever moved
behind Cloudflare, set the SSL mode to **Full (strict)** — on Flexible, Cloudflare
speaks HTTP to an origin that redirects to HTTPS, which is an infinite loop.

## Layout

```
export.sh  deploy.sh  rollback.sh  status.sh  provision.sh
lib/
  ui.sh        output helpers
  stacks.sh    stack identity and ssh plumbing (no paths)
  hosts.sh     host identity: which box, which ssh alias (no paths, no stacks)
  paths.sh     contract validation and lookup
  version.sh   version labelling, from Cargo.toml
stacks/
  _shared/     the VPS-native runtime, shared so stacks cannot drift
  algo_engine/ paths.json, compose, thin entry points, guide, env example
build/         staged bundles (gitignored)
state/         local ship ledger (gitignored)
```

## A note on comments

The repository convention is no comments. These shell scripts are the deliberate
exception: each safety gate here encodes a reason that is expensive to rediscover
during an incident, and the top-level block in each file states its contract. The
Rust source stays comment-free.
