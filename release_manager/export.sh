#!/usr/bin/env bash
# ─────────────────────────────────────────────────────────────────────────────
# export.sh — BUILD stage. Runs ONLY on this computer, never on the VPS.
#
# Responsibilities, and nothing else:
#   1. Determine the version label — the only script that does.
#   2. Build the engine image from the working tree.
#   3. docker save | gzip it into a versioned bundle under build/<host>/.
#   4. Write manifest.json with SHA-256 checksums and git provenance.
#   5. Copy the VPS-native scripts, compose file, paths.json and .env.example
#      into the bundle, so the bundle is everything the VPS needs.
#
# Explicitly NOT this script's job: touching the VPS (deploy.sh), running docker
# compose anywhere (the VPS-native scripts), or any git write.
#
# A BUNDLE IS BUILT FOR ONE HOST
# The engine image is identical on every box, but the public edge is not: each
# host gets its own Caddyfile, and only algo_centrum serves the static site in
# web/. Rather than ship both edges everywhere and choose on arrival, the bundle
# is staged for one host and says so in its manifest, which deploy.sh refuses to
# contradict. That costs a second build to ship the same commit to both boxes;
# it buys a bundle whose contents are exactly what lands, and no file on a live
# box that nothing serves.
#
# Usage:
#   ./release_manager/export.sh --engine --centrum
#   ./release_manager/export.sh --engine --centrum2
# ─────────────────────────────────────────────────────────────────────────────

set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
RM_DIR="$ROOT_DIR/release_manager"
STACKS_SRC="$RM_DIR/stacks"
BUILD_DIR="$RM_DIR/build"

# shellcheck source=lib/ui.sh
source "$RM_DIR/lib/ui.sh"
# shellcheck source=lib/version.sh
source "$RM_DIR/lib/version.sh"
# shellcheck source=lib/stacks.sh
source "$RM_DIR/lib/stacks.sh"
# shellcheck source=lib/hosts.sh
source "$RM_DIR/lib/hosts.sh"
# shellcheck source=lib/paths.sh
source "$RM_DIR/lib/paths.sh"

STACK=''
HOST=''
FANOUT=false
FANOUT_ARGS=()
SKIP_BUILD=false
KEEP_BUNDLES=3

usage() {
    cat <<'USAGE'
Usage: ./release_manager/export.sh --engine <host> [options]

Hosts (one is required; there is no default):
  --centrum       algo_centrum      serves algogon.xyz + the static site
  --centrum2      algo_centrum_2    serves console.gtsalgoresearch.online only
  --all           build a bundle for each host in turn

Builds the engine image from the current working tree and stages a versioned
release bundle under release_manager/build/<host>/. Never touches the VPS.

Options:
  --skip-build   reuse an already-built image with this exact tag
  --keep N       how many past bundles to retain (default 3)
  --help, -h     this message

Version labelling (this is the only script that advances the version):
  clean tree on the exact vX.Y.Z tag  ->  X.Y.Z
  anything else                       ->  <next>-dev.N.gSHA[.dirty]

The canonical version comes from Cargo.toml.
USAGE
}

while [[ $# -gt 0 ]]; do
    case "$1" in
        --engine|engine|algo_engine)
            STACK="$(resolve_stack "$1")" || exit 1; FANOUT_ARGS+=("$1"); shift ;;
        --all)        FANOUT=true; shift ;;
        --skip-build) SKIP_BUILD=true; FANOUT_ARGS+=("$1"); shift ;;
        --keep)
            [[ $# -ge 2 && "$2" =~ ^[0-9]+$ && "$2" -ge 1 ]] \
                || { err "--keep requires a positive integer"; exit 1; }
            KEEP_BUNDLES="$2"; FANOUT_ARGS+=("$1" "$2"); shift 2 ;;
        --help|-h) usage; exit 0 ;;
        *)
            if host_selector_p "$1"; then
                HOST="$(resolve_host "$1")" || exit 1; shift
            else
                err "unknown argument: $1"; usage >&2; exit 1
            fi ;;
    esac
done

[[ -n "$STACK" ]] || { err "a stack is required: --engine"; usage >&2; exit 1; }

if [[ "$FANOUT" == true ]]; then
    [[ -z "$HOST" ]] || { err "--all cannot be combined with a host selector"; exit 1; }
    host_fanout "${BASH_SOURCE[0]}" "${FANOUT_ARGS[@]}"
    exit $?
fi

# export touches no VPS, so BB_SSH_ALIAS is irrelevant here; the host is needed
# only to choose the edge. Resolve it directly rather than through host_require,
# which would accept a bare BB_SSH_ALIAS that names no edge.
[[ -n "$HOST" ]] || { err "a host is required: there is no default"; host_usage; exit 1; }
host_use "$HOST" || exit 1
CADDYFILE_SRC="$(host_attr "$HOST" caddyfile)" || exit 1
BUILD_NAME="$(host_build_dir "$STACK")" || exit 1
HOST_SERVES_WEB="$(host_attr "$HOST" web)" || exit 1

for c in docker jq gzip sha256sum git; do
    command -v "$c" >/dev/null || { err "$c is required"; exit 1; }
done

# ── version label ───────────────────────────────────────────────────────────
CANONICAL="$(cargo_version "$ROOT_DIR/Cargo.toml")" || exit 1
assert_semver "$CANONICAL" || exit 1

if on_exact_release_tag "$ROOT_DIR" "$CANONICAL"; then
    VERSION="$CANONICAL"
    RELEASE_KIND=stable
else
    VERSION="$(dev_version "$(bump_version "$CANONICAL" patch)" "$ROOT_DIR")"
    RELEASE_KIND=dev
fi

STAMP="$(date -u +%Y%m%dT%H%M%SZ)"
BUNDLE="$BUILD_DIR/$BUILD_NAME/${VERSION}-${STAMP}"

GIT_SHA="$(git -C "$ROOT_DIR" rev-parse HEAD 2>/dev/null || echo unknown)"
GIT_BRANCH="$(git -C "$ROOT_DIR" symbolic-ref --short -q HEAD 2>/dev/null || echo detached)"
GIT_DIRTY=false
git_dirty "$ROOT_DIR" && GIT_DIRTY=true

banner "EXPORT · $STACK"
field "environment" "$(stack_attr "$STACK" env)"
field "version"     "$VERSION"
field "kind"        "$RELEASE_KIND"
field "commit"      "${GIT_SHA:0:9}$([[ "$GIT_DIRTY" == true ]] && printf ' (dirty)')"
field "bundle"      "${BUNDLE#"$ROOT_DIR"/}"

PATHS_FILE="$(stack_paths_file "$STACK")" || exit 1
paths_validate "$STACK" "$PATHS_FILE" \
    || { err "the $STACK path contract failed validation — fix stacks/$STACK/paths.json"; exit 1; }
ok "path contract validated"

mkdir -p "$BUNDLE/images"

# A bundle is only meaningful once manifest.json exists. If we abort before that,
# remove the partial directory so deploy.sh's newest-bundle selection can never
# pick up a half-built release.
BUNDLE_COMPLETE=false
cleanup_incomplete_bundle() {
    if [[ "$BUNDLE_COMPLETE" != true && -d "$BUNDLE" ]]; then
        rm -rf -- "$BUNDLE"
        printf '   %sremoved incomplete bundle%s\n' "$c_dim" "$c_rst" >&2
    fi
}
trap cleanup_incomplete_bundle EXIT

# ── build ───────────────────────────────────────────────────────────────────
IMAGE_TAG="$(stack_image_tag "$STACK" engine "$VERSION")"

if [[ "$SKIP_BUILD" == true ]]; then
    section "BUILD IMAGE" "skipped by --skip-build"
    docker image inspect "$IMAGE_TAG" >/dev/null 2>&1 \
        || { err "image not present: $IMAGE_TAG (drop --skip-build?)"; exit 1; }
else
    section "BUILD IMAGE" "$IMAGE_TAG"
    # The optimisation settings are easy to lose silently, and a slower binary is
    # not a build failure -- it ships and nobody notices. Two things must hold:
    # Cargo.toml must carry a [profile.release], and .cargo/config.toml must pin a
    # target-cpu, because the build host is NOT the run host. The Dockerfile copies
    # .cargo explicitly; without that COPY the file sits in the build context and
    # the compiler never sees it.
    grep -q '^\[profile\.release\]' "$ROOT_DIR/Cargo.toml" \
        || { err "Cargo.toml has no [profile.release] section"; exit 1; }
    grep -q 'target-cpu=' "$ROOT_DIR/.cargo/config.toml" 2>/dev/null \
        || { err ".cargo/config.toml does not pin a target-cpu"; exit 1; }
    grep -q 'COPY \.cargo' "$ROOT_DIR/Dockerfile" \
        || { err "Dockerfile does not COPY .cargo — target-cpu would be ignored"; exit 1; }
    ok "release profile and target-cpu $(sed -n 's/.*target-cpu=\([a-z0-9-]*\).*/\1/p' "$ROOT_DIR/.cargo/config.toml") are wired in"

    # Migrations are embedded by include_str!, so the schema travels inside the
    # binary and there is nothing for this script to stage. Two failure modes
    # remain and they differ in volume. Without `COPY migrations` the build fails
    # loudly at compile time -- that already cost one broken build, so gate it so
    # it cannot regress. The quiet one is worse: a new .sql file added to
    # migrations/ but never listed in MIGRATIONS compiles fine and ships a binary
    # whose schema silently lags the repository. Count both sides and refuse on a
    # mismatch.
    grep -q 'COPY migrations' "$ROOT_DIR/Dockerfile" \
        || { err "Dockerfile does not COPY migrations — include_str! cannot resolve"; exit 1; }
    sql_count=$(find "$ROOT_DIR/migrations" -maxdepth 1 -name '*.sql' -type f | wc -l)
    embedded_count=$(grep -o 'include_str!("\.\./\.\./migrations/' "$ROOT_DIR/src/storage/db.rs" | wc -l)
    [ "$sql_count" -eq "$embedded_count" ] \
        || { err "migrations/ holds $sql_count .sql file(s) but db.rs embeds $embedded_count — the schema would ship incomplete"; exit 1; }
    ok "$sql_count migration(s) embedded and reachable from the build context"

    DOCKER_BUILDKIT=1 docker build -t "$IMAGE_TAG" "$ROOT_DIR" \
        || { err "docker build failed"; exit 1; }
    ok "image built"
fi

# Prove the image actually starts and resolves its runtime paths before it is
# archived. Without credentials it must report a configuration fault, not panic or
# miss its binary — anything else means the image is broken regardless of .env.
#
# The engine is a supervised service and deliberately does NOT exit when
# configuration is missing: it keeps the HTTP surface up and serves its own
# diagnosis, so a deploy gate can tell "misconfigured" from "dead". That means this
# check must run it detached and read the log, never `docker run` in a command
# substitution, which waits forever for an exit that is never coming.
section "RUNTIME ACCEPTANCE"
step "image starts and reports missing configuration"
ACCEPT_NAME="bb-accept-$$"
docker rm -f "$ACCEPT_NAME" >/dev/null 2>&1 || true
docker run -d --name "$ACCEPT_NAME" --entrypoint /usr/local/bin/blackbox_trage \
    "$IMAGE_TAG" >/dev/null 2>&1 || { err "image would not start at all"; exit 1; }
sleep 8
ACCEPT_OUT="$(docker logs "$ACCEPT_NAME" 2>&1 || true)"
ACCEPT_STATE="$(docker inspect -f '{{.State.Status}}' "$ACCEPT_NAME" 2>/dev/null || echo missing)"
docker rm -f "$ACCEPT_NAME" >/dev/null 2>&1 || true

if ! printf '%s' "$ACCEPT_OUT" | grep -q 'Missing DHAN_'; then
    err "image did not report missing configuration:"
    printf '%s\n' "$ACCEPT_OUT" | head -5 >&2
    exit 1
fi
# Which variable is named first depends on the order Config::from_env reads them,
# and that has already changed once, so match the family rather than one name.
#
# The console is asserted separately because it is built in its own image stage:
# if the node stage silently produced nothing, the engine would still start and
# serve the API, and the missing interface would only be discovered in production.
if ! printf '%s' "$ACCEPT_OUT" | grep -q 'Serving the console from /app/ui/dist'; then
    err "image does not carry the built console at /app/ui/dist:"
    printf '%s\n' "$ACCEPT_OUT" | head -8 >&2
    exit 1
fi
# Staying up without credentials is the designed behaviour, and the deploy health
# gate depends on it: rolling back cannot fix a missing secret, so a configuration
# fault must not look like a crash.
if [[ "$ACCEPT_STATE" != running ]]; then
    err "image exited on missing configuration; it must stay up and serve /health"
    printf '%s\n' "$ACCEPT_OUT" | head -5 >&2
    exit 1
fi
ok "reports the fault, carries the console, and stays up"

step "runs as a non-root user"
ACCEPT_USER="$(docker run --rm --entrypoint id "$IMAGE_TAG" -un 2>/dev/null || echo root)"
[[ "$ACCEPT_USER" != root ]] || { err "image runs as root"; exit 1; }
ok "runs as $ACCEPT_USER"

# ── save ────────────────────────────────────────────────────────────────────
section "SAVE IMAGE"
declare -A SHA=()
while IFS=: read -r key archive; do
    [[ -n "$key" ]] || continue
    tag="$(stack_image_tag "$STACK" "$key" "$VERSION")"
    step "saving $tag"
    # gzip -n omits the timestamp so identical input yields an identical archive.
    # The checksum then means something across rebuilds.
    docker save "$tag" | gzip -n > "$BUNDLE/images/$archive"
    SHA["$key"]="$(sha256sum "$BUNDLE/images/$archive" | cut -d' ' -f1)"
    ok "$archive  $(du -h "$BUNDLE/images/$archive" | cut -f1)"
done < <(stack_images "$STACK")

# ── stage the VPS-side artifacts ────────────────────────────────────────────
section "STAGE VPS ARTIFACTS"

COMPOSE_NAME="$(stack_attr "$STACK" compose)"
DEPLOY_NAME="$(stack_attr "$STACK" deploy)"
ROLLBACK_NAME="$(stack_attr "$STACK" rollback)"
GUIDE_NAME="$(stack_attr "$STACK" guide)"

# The shipped .env.example is the stack's own copy, not the repository root's, and
# that split has already caused one defect: the stack copy went stale at the auth
# collapse and spent days telling the operator to configure DHAN_AUTH_MODE=token_url
# — a mode that no longer exists — while omitting the TOTP seed that replaced it.
# A reference file that lies is worse than none, and nothing else would catch it,
# because the pipeline checksums the file it is given rather than judging it.
#
# So the two must declare the same variables. Compared on key names only: values
# differ legitimately, the root copy carries local defaults and this one carries
# none, and the header comments are deliberately different for the two audiences.
env_keys() { grep -oE '^[A-Za-z_][A-Za-z0-9_]*=' "$1" | tr -d '=' | sort -u; }
if [[ -f "$ROOT_DIR/.env.example" ]]; then
    if ! DRIFT="$(diff <(env_keys "$ROOT_DIR/.env.example") \
                       <(env_keys "$STACKS_SRC/$STACK/.env.example"))"; then
        err "stacks/$STACK/.env.example declares different variables than .env.example"
        printf '%s\n' "$DRIFT" | sed 's/^</  only in root:  /; s/^>/  only in stack: /' >&2
        exit 1
    fi
    ok ".env.example key sets agree ($(env_keys "$ROOT_DIR/.env.example" | wc -l) variables)"
fi

cp "$STACKS_SRC/$STACK/$COMPOSE_NAME"  "$BUNDLE/$COMPOSE_NAME"
cp "$STACKS_SRC/$STACK/$DEPLOY_NAME"   "$BUNDLE/$DEPLOY_NAME"
cp "$STACKS_SRC/$STACK/$ROLLBACK_NAME" "$BUNDLE/$ROLLBACK_NAME"
cp "$STACKS_SRC/$STACK/.env.example"   "$BUNDLE/.env.example"
[[ -f "$STACKS_SRC/$STACK/$GUIDE_NAME" ]] && cp "$STACKS_SRC/$STACK/$GUIDE_NAME" "$BUNDLE/$GUIDE_NAME"

# The shared runtime library travels with every bundle, so a stack directory on
# the VPS is self-sufficient over nothing but SSH.
cp "$STACKS_SRC/_shared/_bb_lib.sh"      "$BUNDLE/_bb_lib.sh"
cp "$STACKS_SRC/_shared/_bb_deploy.sh"   "$BUNDLE/_bb_deploy.sh"
cp "$STACKS_SRC/_shared/_bb_rollback.sh" "$BUNDLE/_bb_rollback.sh"
chmod +x "$BUNDLE/$DEPLOY_NAME" "$BUNDLE/$ROLLBACK_NAME"

# The public edge travels with the release, so the served content is versioned
# with the engine and covered by the same checksum manifest. Caddy itself is a
# pinned upstream image pulled on the VPS, so nothing is built for it here.
if [[ "$(jq -r '.web.enabled // false' "$PATHS_FILE")" == "true" ]]; then
    [[ -f "$STACKS_SRC/$STACK/$CADDYFILE_SRC" ]] \
        || { err "web is enabled but stacks/$STACK/$CADDYFILE_SRC is missing"; exit 1; }
    # Staged under the plain name the compose file bind-mounts, so the VPS never
    # learns which host it is and nothing downstream has to choose.
    cp "$STACKS_SRC/$STACK/$CADDYFILE_SRC" "$BUNDLE/Caddyfile"

    # Only algo_centrum owns a public apex to serve the static site from. On a
    # host that serves no web, staging web/ would put files on a live box that
    # nothing routes to, and --delete would keep them in step forever.
    if [[ "$HOST_SERVES_WEB" != true ]]; then
        ok "staged $CADDYFILE_SRC as Caddyfile; web/ skipped for this host"
    else
    [[ -f "$ROOT_DIR/web/index.html" ]] \
        || { err "web is enabled but web/index.html is missing"; exit 1; }
    mkdir -p "$BUNDLE/web"
    # Explicit file types only: never sweep an editor swap file or a stray key
    # into a directory that gets served to the public internet.
    # .txt is here for robots.txt. Without it the file is tracked, committed and
    # never shipped, and the only symptom is a 404 nobody looks for.
    find "$ROOT_DIR/web" -maxdepth 1 -type f \
        \( -name '*.html' -o -name '*.css' -o -name '*.js' -o -name '*.svg' \
           -o -name '*.png' -o -name '*.webp' -o -name '*.ico' -o -name '*.woff2' \
           -o -name '*.txt' \) \
        -exec cp -- {} "$BUNDLE/web/" \;
    ok "staged $CADDYFILE_SRC as Caddyfile and $(find "$BUNDLE/web" -type f | wc -l) web file(s)"
    fi
fi

# The login sidecar's scripts travel with the release. The compose file bind-mounts
# ./sidecar into the login container, and a bind mount of a missing path silently
# becomes an empty DIRECTORY rather than an error -- the container would then start
# and die on `cp /srv/sidecar/*.mjs`, which reads as a broken image and not a
# missing file. Gate on the two scripts existing, and stage .mjs only, so no stray
# file reaches a container that holds a PIN and a live TOTP.
if grep -q '\./sidecar:' "$BUNDLE/$COMPOSE_NAME"; then
    for script in server.mjs login.mjs; do
        [[ -f "$ROOT_DIR/sidecar/$script" ]] \
            || { err "compose mounts ./sidecar but sidecar/$script is missing"; exit 1; }
    done
    mkdir -p "$BUNDLE/sidecar"
    find "$ROOT_DIR/sidecar" -maxdepth 1 -type f -name '*.mjs' \
        -exec cp -- {} "$BUNDLE/sidecar/" \;
    # The pinned playwright version appears in two places that must agree: the
    # image tag and the npm install in the same service. A mismatch installs a
    # package expecting browser revisions the image does not carry, and the only
    # symptom is "Executable doesn't exist" at the first login attempt.
    IMAGE_PW="$(sed -n 's|.*mcr\.microsoft\.com/playwright:v\([0-9.]*\)-.*|\1|p' \
        "$BUNDLE/$COMPOSE_NAME" | head -1)"
    NPM_PW="$(sed -n 's|.*playwright@\([0-9.]*\).*|\1|p' "$BUNDLE/$COMPOSE_NAME" | head -1)"
    [[ -n "$IMAGE_PW" && "$IMAGE_PW" == "$NPM_PW" ]] \
        || { err "playwright image tag ($IMAGE_PW) and npm pin ($NPM_PW) disagree"; exit 1; }
    ok "staged $(find "$BUNDLE/sidecar" -type f | wc -l) sidecar script(s), playwright $IMAGE_PW"
fi

# paths.json is the hand-edited canonical contract: the sole authority for every
# path this bundle will use. Copied byte for byte — never generated here.
cp "$PATHS_FILE" "$BUNDLE/paths.json"
PATHS_SHA="$(sha256sum "$BUNDLE/paths.json" | cut -d' ' -f1)"
COMPOSE_SHA="$(sha256sum "$BUNDLE/$COMPOSE_NAME" | cut -d' ' -f1)"
ok "staged compose, scripts, .env.example and paths.json"

# ── manifest ────────────────────────────────────────────────────────────────
section "MANIFEST"

IMAGES_JSON='{}'
while IFS=: read -r key archive; do
    [[ -n "$key" ]] || continue
    IMAGES_JSON="$(printf '%s' "$IMAGES_JSON" | jq \
        --arg k "$key" \
        --arg tag "$(stack_image_tag "$STACK" "$key" "$VERSION")" \
        --arg archive "images/$archive" \
        --arg sha "${SHA[$key]:-}" \
        '.[$k] = {tag: $tag, archive: $archive, sha256: $sha}')"
done < <(stack_images "$STACK")

jq -n \
    --arg version "$VERSION" \
    --arg kind "$RELEASE_KIND" \
    --arg stack "$STACK" \
    --arg host "$HOST" \
    --arg edge "$CADDYFILE_SRC" \
    --arg environment "$(stack_attr "$STACK" env)" \
    --arg created_at "$STAMP" \
    --arg git_sha "$GIT_SHA" \
    --arg git_branch "$GIT_BRANCH" \
    --argjson git_dirty "$GIT_DIRTY" \
    --arg compose_file "$COMPOSE_NAME" \
    --arg compose_sha "$COMPOSE_SHA" \
    --arg paths_sha "$PATHS_SHA" \
    --argjson images "$IMAGES_JSON" \
    '{version: $version, kind: $kind, stack: $stack, host: $host,
      edge: $edge, environment: $environment,
      created_at: $created_at,
      git_sha: $git_sha, git_branch: $git_branch, git_dirty: $git_dirty,
      compose: {file: $compose_file, sha256: $compose_sha},
      paths: {file: "paths.json", sha256: $paths_sha},
      images: $images}' > "$BUNDLE/manifest.json"

jq empty "$BUNDLE/manifest.json" || { err "generated an invalid manifest"; exit 1; }

# A flat checksum list too, so sha256sum -c works on the VPS without jq. Every
# path must resolve relative to the stack directory, because both verifiers run
# `cd <stack_dir> && sha256sum -c checksums.sha256`.
( cd "$BUNDLE" && find . -type f ! -name 'checksums.sha256' -print0 \
    | sort -z | xargs -0 -r sha256sum > checksums.sha256 )

BUNDLE_COMPLETE=true
ok "manifest.json and checksums.sha256 written"

# ── retention ───────────────────────────────────────────────────────────────
mapfile -t old < <(bundle_dirs_oldest_first "$BUILD_DIR/$BUILD_NAME")
if (( ${#old[@]} > KEEP_BUNDLES )); then
    for v in "${old[@]:0:$(( ${#old[@]} - KEEP_BUNDLES ))}"; do
        rm -rf -- "$BUILD_DIR/$BUILD_NAME/$v" && info "pruned old bundle $v"
    done
fi

banner "BUNDLE READY"
field "stack"   "$STACK"
field "host"    "$(host_attr "$HOST" label) [$CADDYFILE_SRC]"
field "version" "$VERSION"
field "path"    "${BUNDLE#"$ROOT_DIR"/}"
field "size"    "$(du -sh "$BUNDLE" | cut -f1)"
printf '\n   Next:  ./release_manager/deploy.sh --engine --%s\n\n' "$HOST"
