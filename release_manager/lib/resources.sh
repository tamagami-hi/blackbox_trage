#!/usr/bin/env bash
# ─────────────────────────────────────────────────────────────────────────────
# resources.sh — what the VPS has left, measured on the VPS.
#
# One read-only SSH round trip. It starts no container, writes no file, and never
# touches .env. It cannot fail a caller: every branch returns 0, because a report
# that breaks a successful deploy is worse than no report.
#
# Three measurement decisions that are not arbitrary:
#
# 1. RAM comes from /proc/meminfo, not `free`. free's column meanings have changed
#    across procps versions, and "used" there is derived. MemAvailable is the
#    kernel's own estimate of what a new allocation can actually get, so
#    used = MemTotal - MemAvailable is the number that predicts an OOM. It reads
#    higher than free's "used" because it declines to count reclaimable cache as
#    free, which on a 908 MiB box is the honest direction to err.
#
# 2. Per-container percentages are computed here, NOT taken from
#    `docker stats {{.MemPerc}}`. That field is relative to the container's own
#    limit when one is set: bb-login reports 21.65% of its 512 MiB cap, which is
#    12.2% of the host and would overstate pressure by 1.8x if printed as-is.
#    Only {{.MemUsage}} is host-absolute, so that is what gets parsed.
#
# 3. Units are MiB and labelled MiB. Every figure already on record for this box
#    is binary — 908 MiB of RAM, 167 MiB Chromium peak, 4 GiB swap — and decimal
#    MB would make new output silently incomparable with that history by ~4.8%.
# ─────────────────────────────────────────────────────────────────────────────

RESOURCE_WARN_MEM_PCT="${RESOURCE_WARN_MEM_PCT:-85}"
RESOURCE_WARN_DISK_PCT="${RESOURCE_WARN_DISK_PCT:-85}"
RESOURCE_WARN_SWAP_PCT="${RESOURCE_WARN_SWAP_PCT:-25}"

# Emits key=value lines. Anything unavailable is simply absent, so the renderer
# omits that line rather than printing a zero it invented.
resource_probe() {
    bb_ssh "bash -s" 2>/dev/null <<'REMOTE' || true
set -u

awk '/^MemTotal:/     {printf "mem_total_kib=%s\n", $2}
     /^MemAvailable:/ {printf "mem_avail_kib=%s\n", $2}
     /^SwapTotal:/    {printf "swap_total_kib=%s\n", $2}
     /^SwapFree:/     {printf "swap_free_kib=%s\n", $2}' /proc/meminfo 2>/dev/null

df -B1 --output=target,size,used,avail / 2>/dev/null | tail -n1 \
    | awk '{printf "fs=root|%s|%s|%s|%s\n", $1, $2, $3, $4}'

# The filesystem that actually fills up is whichever holds the docker data root:
# images, volumes and build cache all live there. Reported separately only when
# it is not the same mount as /, so the common single-disk case prints once.
root_dir="$(docker info --format '{{.DockerRootDir}}' 2>/dev/null || true)"
if [ -n "$root_dir" ] && [ -d "$root_dir" ]; then
    df -B1 --output=target,size,used,avail "$root_dir" 2>/dev/null | tail -n1 \
        | awk -v d="$root_dir" '$1 != "/" {printf "fs=docker(%s)|%s|%s|%s|%s\n", d, $1, $2, $3, $4}'
fi

# --no-stream still samples for about a second per container; the timeout is so a
# busy daemon cannot hang a deploy that has already succeeded.
timeout 25 docker stats --no-stream --format '{{.Name}} {{.MemUsage}}' 2>/dev/null \
    | awk 'NF >= 2 {printf "container=%s|%s\n", $1, $2}'

docker system df --format '{{.Type}}|{{.Size}}|{{.Reclaimable}}' 2>/dev/null \
    | awk -F'|' 'NF >= 2 {printf "dockerdf=%s|%s|%s\n", $1, $2, ($3 == "" ? "-" : $3)}'
REMOTE
}

# Renders the probe. Percentages are used/total so they answer "how much is gone";
# the absolute remainder is printed beside each one so the reading is actionable
# without arithmetic.
resource_report() {
    local raw
    raw="$(resource_probe)"

    if [[ -z "$raw" ]]; then
        warn "resource probe returned nothing — the VPS may be unreachable"
        return 0
    fi

    local mem_total mem_avail swap_total swap_free
    mem_total="$(sed -n 's/^mem_total_kib=//p' <<<"$raw" | tail -n1)"
    mem_avail="$(sed -n 's/^mem_avail_kib=//p' <<<"$raw" | tail -n1)"
    swap_total="$(sed -n 's/^swap_total_kib=//p' <<<"$raw" | tail -n1)"
    swap_free="$(sed -n 's/^swap_free_kib=//p' <<<"$raw" | tail -n1)"

    local mem_pct='' disk_pct='' swap_pct=''

    if [[ -n "$mem_total" && -n "$mem_avail" && "$mem_total" -gt 0 ]]; then
        read -r mem_pct _ <<<"$(awk -v t="$mem_total" -v a="$mem_avail" 'BEGIN {
            used = t - a
            printf "%.1f %s", used * 100 / t, "x"
        }')"
        field "RAM" "$(awk -v t="$mem_total" -v a="$mem_avail" 'BEGIN {
            used = (t - a) / 1024
            printf "%6.0f / %-6.0f MiB used   %5.1f%%    %.0f MiB available",
                   used, t / 1024, used * 100 / (t / 1024), a / 1024
        }')"
    fi

    if [[ -n "$swap_total" && -n "$swap_free" ]]; then
        if [[ "$swap_total" -eq 0 ]]; then
            field "Swap" "none configured"
        else
            read -r swap_pct _ <<<"$(awk -v t="$swap_total" -v f="$swap_free" 'BEGIN {
                printf "%.1f %s", (t - f) * 100 / t, "x"
            }')"
            field "Swap" "$(awk -v t="$swap_total" -v f="$swap_free" 'BEGIN {
                used = (t - f) / 1024
                printf "%6.0f / %-6.0f MiB used   %5.1f%%    %.0f MiB free",
                       used, t / 1024, used * 100 / (t / 1024), f / 1024
            }')"
        fi
    fi

    local line label target size used avail root_size=''
    while IFS= read -r line; do
        [[ -n "$line" ]] || continue
        IFS='|' read -r label target size used avail <<<"$line"
        [[ -n "$size" && "$size" -gt 0 ]] 2>/dev/null || continue
        if [[ "$label" == root ]]; then
            root_size="$size"
            read -r disk_pct _ <<<"$(awk -v u="$used" -v s="$size" 'BEGIN {
                printf "%.1f %s", u * 100 / s, "x"
            }')"
        fi
        field "Disk $target" "$(awk -v u="$used" -v s="$size" -v a="$avail" 'BEGIN {
            m = 1024 * 1024
            printf "%6.0f / %-6.0f MiB used   %5.1f%%    %.0f MiB free",
                   u / m, s / m, u * 100 / s, a / m
        }')"
    done <<<"$(sed -n 's/^fs=//p' <<<"$raw")"

    # Containers, largest first, each as a share of host RAM rather than of its own
    # limit. The total is what to compare against the RAM line above.
    local containers
    containers="$(sed -n 's/^container=//p' <<<"$raw")"
    if [[ -n "$containers" && -n "$mem_total" && "$mem_total" -gt 0 ]]; then
        printf '\n'
        awk -F'|' -v total_kib="$mem_total" '
            function to_mib(v,    n, u) {
                n = v + 0
                u = v
                sub(/^[0-9.]+/, "", u)
                if (u == "B")               return n / 1048576
                if (u == "KiB" || u == "kB") return n / 1024
                if (u == "MiB" || u == "MB") return n
                if (u == "GiB" || u == "GB") return n * 1024
                if (u == "TiB" || u == "TB") return n * 1048576
                return 0
            }
            NF >= 2 {
                mib = to_mib($2)
                name[NR] = $1
                val[NR] = mib
                sum += mib
                n = NR
            }
            END {
                host = total_kib / 1024
                printf "     %-14s %.0f MiB across %d container(s), %.1f%% of RAM\n",
                       "containers", sum, n, sum * 100 / host
                for (i = 1; i <= n; i++) {
                    best = -1
                    for (j = 1; j <= n; j++)
                        if (!done[j] && val[j] > best) { best = val[j]; pick = j }
                    if (best < 0) break
                    done[pick] = 1
                    printf "     %-14s %6.0f MiB   %5.1f%%\n",
                           "  " name[pick], val[pick], val[pick] * 100 / host
                }
            }' <<<"$containers"
    fi

    # Docker reports these in decimal SI units while everything above is binary, so
    # they are converted rather than echoed — mixing GB and MiB in one report is how
    # a 4.3 GB images line gets read as 4.3 GiB and the disk maths comes out wrong.
    local df_lines
    df_lines="$(sed -n 's/^dockerdf=//p' <<<"$raw")"
    if [[ -n "$df_lines" ]]; then
        printf '\n'
        awk -F'|' -v disk_b="${root_size:-0}" '
            function to_mib(v,    n, u) {
                gsub(/ .*$/, "", v)
                n = v + 0
                u = v
                sub(/^[0-9.]+/, "", u)
                if (u == "B")  return n / 1048576
                if (u == "kB") return n * 1000 / 1048576
                if (u == "MB") return n * 1000000 / 1048576
                if (u == "GB") return n * 1000000000 / 1048576
                if (u == "TB") return n * 1000000000000 / 1048576
                if (u == "KiB") return n / 1024
                if (u == "MiB") return n
                if (u == "GiB") return n * 1024
                if (u == "TiB") return n * 1048576
                return 0
            }
            function short(t) {
                if (t ~ /^Images/)        return "images"
                if (t ~ /^Containers/)    return "containers"
                if (t ~ /^Local Volumes/) return "volumes"
                if (t ~ /^Build Cache/)   return "build cache"
                return tolower(t)
            }
            NF >= 2 {
                n++
                name[n] = short($1)
                size[n] = to_mib($2)
                recl[n] = to_mib($3)
                total += size[n]
                total_recl += recl[n]
            }
            END {
                if (disk_b > 0)
                    printf "     %-14s %.0f MiB on disk, %.1f%% of the filesystem, %.0f MiB reclaimable\n",
                           "docker", total, total * 100 / (disk_b / 1048576), total_recl
                else
                    printf "     %-14s %.0f MiB on disk, %.0f MiB reclaimable\n",
                           "docker", total, total_recl
                for (i = 1; i <= n; i++)
                    printf "     %-14s %6.0f MiB%s\n", "  " name[i], size[i],
                           (recl[i] >= 1 ? sprintf("   %.0f MiB reclaimable", recl[i]) : "")
            }' <<<"$df_lines"
        info "docker counts each image in full, so shared layers are double-counted:"
        info "pruning four images here once reclaimed 258 MB, not the 800 MB implied"
    fi

    printf '\n'
    local pressured=false
    if [[ -n "$mem_pct" ]] && awk -v v="$mem_pct" -v t="$RESOURCE_WARN_MEM_PCT" \
            'BEGIN {exit !(v >= t)}'; then
        warn "RAM at ${mem_pct}% — over the ${RESOURCE_WARN_MEM_PCT}% mark"
        pressured=true
    fi
    if [[ -n "$disk_pct" ]] && awk -v v="$disk_pct" -v t="$RESOURCE_WARN_DISK_PCT" \
            'BEGIN {exit !(v >= t)}'; then
        warn "disk at ${disk_pct}% — over the ${RESOURCE_WARN_DISK_PCT}% mark"
        pressured=true
    fi
    # Swap in use is not a fault here: it was added as the safety net for Chromium's
    # login peak. Sustained use is the signal, because it means the net is carrying
    # load rather than standing by.
    if [[ -n "$swap_pct" ]] && awk -v v="$swap_pct" -v t="$RESOURCE_WARN_SWAP_PCT" \
            'BEGIN {exit !(v >= t)}'; then
        warn "swap at ${swap_pct}% — the Chromium safety net is carrying real load"
        pressured=true
    fi
    [[ "$pressured" == true ]] || ok "headroom on RAM, swap and disk"

    return 0
}
