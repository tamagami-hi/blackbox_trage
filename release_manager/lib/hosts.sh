#!/usr/bin/env bash
# ─────────────────────────────────────────────────────────────────────────────
# hosts.sh — the host registry.
#
# AUTHORITY BOUNDARY
# This file owns HOST identity only: ids, selector resolution, the ssh alias
# each id maps to, and descriptive metadata. It owns NO paths and NO stack
# identity. A stack says WHAT is deployed; a host says WHERE. The two axes are
# independent: the same stack ships to every host, and adding a box is an edit
# to the table below and to ~/.ssh/config, nowhere else.
#
# THERE IS DELIBERATELY NO DEFAULT HOST
# Both boxes run the same stack against different broker accounts and different
# public hostnames. Shipping to the wrong one is a production incident on a live
# trading system, and a silent default is exactly how that happens at 09:14 on a
# Monday. Every entry point requires an explicit selector, or an operator-set
# BB_SSH_ALIAS for a host that is not in this table.
#
# The ssh alias is the only value here that becomes ssh argv. It is resolved
# from this table rather than from user input, and bb_ssh_opts charset-validates
# it again before use.
# ─────────────────────────────────────────────────────────────────────────────

BB_HOSTS=(centrum centrum2)

BB_HOST="${BB_HOST:-}"

# host_attr <host> <attr> — echo one attribute, or return 1.
#
#   alias      ssh config alias; must exist in ~/.ssh/config
#   label      the EC2 Name tag, used in prompts and output
#   site       the public hostname this box serves
#   account    which broker account it trades, for the confirmation prompt
#   caddyfile  which edge config in stacks/<stack>/ this box gets
#   web        whether the static site in web/ is served from this box
#   paths      the tracked path contract this box deploys against, a file in
#              stacks/<stack>/ (a filename only: the paths stay in the contract)
#   build      this host's bundle directory under build/
host_attr() {
    local host="$1" attr="$2"
    case "$host" in
        centrum)
            case "$attr" in
                alias)     printf 'algo_engine\n' ;;
                label)     printf 'algo_centrum\n' ;;
                site)      printf 'algogon.xyz\n' ;;
                account)   printf 'dhan-primary\n' ;;
                caddyfile) printf 'Caddyfile.centrum\n' ;;
                paths)     printf 'paths.json\n' ;;
                web)       printf 'true\n' ;;
                build)     printf 'algo_engine\n' ;;
                *) return 1 ;;
            esac ;;
        centrum2)
            case "$attr" in
                alias)     printf 'algo_engine_2\n' ;;
                label)     printf 'algo_centrum_2\n' ;;
                site)      printf 'console.gtsalgoresearch.online\n' ;;
                account)   printf 'dhan-secondary\n' ;;
                caddyfile) printf 'Caddyfile.centrum2\n' ;;
                paths)     printf 'paths.centrum2.json\n' ;;
                # gtsalgoresearch.online's apex is a different EC2 entirely, so
                # this box owns one hostname and serves no static site. web/ is
                # not staged into its bundle and never reaches it.
                web)       printf 'false\n' ;;
                build)     printf 'algo_engine_2\n' ;;
                *) return 1 ;;
            esac ;;
        *) return 1 ;;
    esac
}

is_host() {
    local h
    for h in "${BB_HOSTS[@]}"; do [[ "$h" == "$1" ]] && return 0; done
    return 1
}

# host_selector_p <arg> — true when arg is a host keyword, so entry scripts can
# recognise one without duplicating the alias list in every case statement.
host_selector_p() {
    case "${1:-}" in
        --centrum|centrum|algo_centrum|--one|--primary) return 0 ;;
        --centrum2|centrum2|algo_centrum_2|--two|--secondary) return 0 ;;
        *) return 1 ;;
    esac
}

resolve_host() {
    case "${1:-}" in
        --centrum|centrum|algo_centrum|--one|--primary) printf 'centrum\n' ;;
        --centrum2|centrum2|algo_centrum_2|--two|--secondary) printf 'centrum2\n' ;;
        *) printf 'Unknown host selector: %s\n' "${1:-<empty>}" >&2
           host_usage >&2
           return 1 ;;
    esac
}

host_usage() {
    local h
    printf 'Expected one of:\n' >&2
    for h in "${BB_HOSTS[@]}"; do
        printf '  --%-9s %s (%s)\n' \
            "$h" "$(host_attr "$h" label)" "$(host_attr "$h" site)" >&2
    done
    printf '  --all       every host above, one after another\n' >&2
}

# host_use <host> — bind the session to one host by setting the alias that
# bb_ssh reads. Exported so the VPS-native scripts and resources.sh inherit it.
host_use() {
    local host="$1" alias
    alias="$(host_attr "$host" alias)" || {
        printf 'host_use: unknown host: %s\n' "$host" >&2
        return 1
    }
    BB_HOST="$host"
    BB_SSH_ALIAS="$alias"
    export BB_HOST BB_SSH_ALIAS
}

# host_require <host-var> — fail closed when no host was selected. An operator
# who sets BB_SSH_ALIAS directly is targeting a box outside this table on
# purpose, which is allowed and says so in the output.
host_require() {
    local host="${1:-}"
    if [[ -n "$host" ]]; then
        host_use "$host" || return 1
        return 0
    fi
    if [[ -n "${BB_SSH_ALIAS:-}" ]]; then
        BB_HOST='(BB_SSH_ALIAS)'
        export BB_HOST
        return 0
    fi
    printf 'A host is required: there is no default.\n' >&2
    host_usage >&2
    return 1
}

# host_describe — one line naming the box a command is about to act on, so the
# confirmation prompt never says only "the VPS".
host_describe() {
    if [[ "$BB_HOST" == '(BB_SSH_ALIAS)' ]]; then
        printf '%s (BB_SSH_ALIAS override)\n' "$BB_SSH_ALIAS"
        return 0
    fi
    printf '%s [%s] %s\n' \
        "$(host_attr "$BB_HOST" label)" \
        "$BB_SSH_ALIAS" \
        "$(host_attr "$BB_HOST" account)"
}

# host_fanout <script> <arg...> — re-invoke an entry point once per host.
#
# Running the whole pipeline per host in a loop inside each script would mean
# restructuring several hundred lines of straight-line code that assumes one
# target. Re-invoking is the same work with none of that risk: each host gets a
# clean process, its own preconditions, and its own confirmation, and the first
# failure stops the rest rather than limping on to the second live box.
host_fanout() {
    local script="$1"; shift
    local h status=0
    for h in "${BB_HOSTS[@]}"; do
        printf '\n─── %s ───\n' "$(host_attr "$h" label)"
        "$script" "$@" "--$h" || { status=$?; break; }
    done
    return "$status"
}

# host_build_dir <stack> — the bundle directory for the bound host, absolute
# under build/. Named after the box rather than nested under the stack so the
# two are siblings on disk and obvious at a glance: algo_engine, algo_engine_2.
#
# The BB_SSH_ALIAS override names no host in the table and therefore no build
# directory, so it falls back to the stack's own name. Exporting for such a box
# is not supported; deploying a hand-picked bundle to one is.
host_build_dir() {
    local stack="${1:-}" name
    if [[ "$BB_HOST" == '(BB_SSH_ALIAS)' || -z "$BB_HOST" ]]; then
        printf '%s\n' "$stack"
        return 0
    fi
    name="$(host_attr "$BB_HOST" build)" || return 1
    printf '%s\n' "$name"
}
