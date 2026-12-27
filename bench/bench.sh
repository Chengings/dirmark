#!/usr/bin/env bash
# Benchmark dirmark's non-interactive start-up paths with hyperfine.
# Plan and budgets: docs/dirmark-plan-2026-11-18.md, Phase 12.
set -euo pipefail

usage() {
    cat <<'EOF'
Usage: bench/bench.sh [--label NAME] [--runs N] [--compare BASE.json [--current CUR.json]]

  --label NAME      Suffix for the results file name (e.g. baseline, phase13)
  --runs N          hyperfine runs per command (default 200)
  --compare FILE    Compare this run against a previous results JSON and
                    check the Phase 12 budgets; exit 3 on a breach,
                    or if a command in FILE is missing from this run
  --current FILE    With --compare: skip benchmarking and compare FILE instead

Results: bench/results/<YYYY-MM-DD>-<commit>[-dirty][-<label>].{md,json}
If that name is taken, -<HHMMSS> is added: results are never overwritten.
EOF
}

# Budgets (figures chosen in the plan, not an external standard)
readonly PCT_BUDGET=20       # % median regression for commands in the baseline
readonly NEW_CMD_BUDGET_MS=1 # new commands: ms over the baseline `list` median
readonly FISH_TAB_BUDGET_MS=20
readonly SIZE_BUDGET=10      # % binary growth

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"

label="" compare="" current="" runs=200 warmup=10
while (($#)); do
    case $1 in
        --label) label=${2:?--label needs a value}; shift 2 ;;
        --runs) runs=${2:?--runs needs a value}; shift 2 ;;
        --compare) compare=${2:?--compare needs a file}; shift 2 ;;
        --current) current=${2:?--current needs a file}; shift 2 ;;
        -h | --help) usage; exit 0 ;;
        *) echo "bench: unknown argument: $1" >&2; usage >&2; exit 2 ;;
    esac
done

if [[ -n $current && -z $compare ]]; then
    echo "bench: --current requires --compare" >&2
    exit 2
fi

for tool in hyperfine jq cargo git; do
    command -v "$tool" >/dev/null || { echo "bench: $tool not found" >&2; exit 2; }
done

# POSIX single-quote a word for hyperfine's shell-words splitting (-N)
sq() { printf "'%s'" "${1//\'/\'\\\'\'}"; }

# Append a command to names/cmds if this build supports it, else record it
# as skipped. Args: name, "output"|"any" (must print something?), words...
try_add() {
    local name=$1 want=$2 text w cmd=""
    shift 2
    if text=$(DIRMARK_FILE=$file PATH="$root/target/release:$PATH" "$@" 2>/dev/null) \
        && { [[ $want == any ]] || [[ -n $text ]]; }; then
        for w in "$@"; do cmd+="${cmd:+ }$(sq "$w")"; done
        names+=("$name")
        cmds+=("$cmd")
    else
        skipped+=("$fx/$name")
        echo "bench: $fx/$name: n/a (not supported by this build)" >&2
    fi
}

run_benchmarks() {
    cargo build --release --quiet
    local bin=$root/target/release/dirmark
    local size
    size=$(stat -f%z "$bin" 2>/dev/null || stat -c%s "$bin")

    local hash
    hash=$(git rev-parse --short HEAD)
    git diff --quiet HEAD -- src Cargo.toml Cargo.lock || hash+="-dirty"
    out=bench/results/$(date +%F)-$hash${label:+-$label}
    # Never overwrite results: they may be the --compare baseline
    if [[ -e $out.json || -e $out.md ]]; then out+=-$(date +%H%M%S); fi
    mkdir -p bench/results

    # Darwin temp dir: left for the OS to clean
    local tmp
    tmp=$(mktemp -d "${TMPDIR:-/tmp}/dirmark-bench.XXXXXX")

    # Fish end-to-end Tab: only once completions exist in the repo
    local fish_ok=false
    if command -v fish >/dev/null && [[ -f shell/completions/dirmark.fish ]]; then
        fish_ok=true
        local setup
        setup="set -p fish_complete_path $(sq "$root/shell/completions")
set -p fish_function_path $(sq "$root/shell")"
        printf '%s\n' "$setup" >"$tmp/true.fish"
        printf '%s\n%s\n' "$setup" "complete -C 'dm '" >"$tmp/tab.fish"
    fi

    local skipped=() fx file lookup
    for fx in small large; do
        file=$root/bench/fixtures/$fx.toml
        case $fx in
            small) lookup="iCloud Drive Root" ;;
            large) lookup="Bookmark 500 & co" ;;
        esac
        names=() cmds=()

        try_add version any "$bin" --version
        try_add list output "$bin" list
        try_add lookup output "$bin" "$lookup"
        try_add complete-names output "$bin" complete-names
        if $fish_ok; then
            try_add fish-true any fish --no-config "$tmp/true.fish"
            try_add fish-tab output fish --no-config "$tmp/tab.fish"
        fi

        local args=() i
        for i in "${!names[@]}"; do args+=(-n "${names[i]}" "${cmds[i]}"); done

        echo "== fixture: $fx ==" >&2
        DIRMARK_FILE=$file PATH="$root/target/release:$PATH" \
            hyperfine -N --warmup "$warmup" --runs "$runs" \
            --export-json "$tmp/$fx.json" "${args[@]}" >&2

        jq --arg fx "$fx" '[.results[] | {
            fixture: $fx, name: .command,
            median, mean, stddev, min, max,
            p95: (.times | sort | .[(length * 0.95 | floor)])
        }]' "$tmp/$fx.json" >"$tmp/$fx.rows.json"
    done

    local mem machine cpu
    mem=$(memory_pressure 2>/dev/null | tail -1 || true)
    # OS, architecture and chip only: `uname -a` would record the hostname
    cpu=$(sysctl -n machdep.cpu.brand_string 2>/dev/null \
        || awk -F': ' '/model name/ {print $2; exit}' /proc/cpuinfo 2>/dev/null \
        || true)
    machine="$(uname -sr) $(uname -m), ${cpu:-unknown CPU}"

    jq -s \
        --arg commit "$hash" --arg date "$(date '+%F %T %Z')" \
        --arg machine "$machine" --arg hf "$(hyperfine --version)" \
        --arg mem "${mem:-unknown}" --argjson runs "$runs" --argjson size "$size" \
        --argjson skipped "$(printf '%s\n' ${skipped[@]+"${skipped[@]}"} | jq -R . | jq -s 'map(select(. != ""))')" \
        '{meta: {commit: $commit, date: $date, machine: $machine, hyperfine: $hf,
                 memory: $mem, runs: $runs},
          size_bytes: $size, skipped: $skipped, results: add}' \
        "$tmp/small.rows.json" "$tmp/large.rows.json" >"$out.json"

    jq -r '
        def ms: . * 1000 * 100 | round / 100;
        "# dirmark benchmark — \(.meta.commit)",
        "",
        "- Date: \(.meta.date)",
        "- Machine: \(.meta.machine)",
        "- \(.meta.hyperfine), \(.meta.runs) runs, `-N`, warmup 10",
        "- Memory: \(.meta.memory)",
        "- Release binary: \(.size_bytes) bytes",
        "- Not supported by this build: \(if (.skipped | length) == 0 then "none" else (.skipped | join(", ")) end)",
        "",
        "| Fixture | Command | Median (ms) | Mean ± σ (ms) | p95 (ms) | Min (ms) |",
        "|---------|---------|------------:|--------------:|---------:|---------:|",
        (.results[] | "| \(.fixture) | `\(.name)` | \(.median | ms) | \(.mean | ms) ± \(.stddev | ms) | \(.p95 | ms) | \(.min | ms) |")
    ' "$out.json" >"$out.md"

    echo "bench: wrote $out.md and $out.json" >&2
    current=$out.json
}

compare_results() {
    local base=$1 cur=$2
    jq -r -n \
        --slurpfile b "$base" --slurpfile c "$cur" \
        --argjson pct "$PCT_BUDGET" --argjson newms "$NEW_CMD_BUDGET_MS" \
        --argjson fishms "$FISH_TAB_BUDGET_MS" --argjson sizepct "$SIZE_BUDGET" '
        def ms: . * 1000 * 100 | round / 100;
        def r2: . * 100 | round / 100;
        $b[0] as $B | $c[0] as $C |
        def ref($fx; $n): [$B.results[] | select(.fixture == $fx and .name == $n)][0];
        def cur($fx; $n): [$C.results[] | select(.fixture == $fx and .name == $n)][0];
        [
          ($C.results[] | select(.name != "fish-true" and .name != "fish-tab") as $r
            | ref($r.fixture; $r.name) as $p
            | if $p then
                (($r.median / $p.median - 1) * 100) as $d
                | {row: "\($r.fixture)\t\($r.name)\t\($r.median | ms)\t\($p.median | ms) (\($r.name))\t\($d | r2)%\t\($pct)%",
                   breach: ($d > $pct)}
              else
                ref($r.fixture; "list") as $l
                | if $l then
                    (($r.median - $l.median) * 1000) as $d
                    | {row: "\($r.fixture)\t\($r.name)\t\($r.median | ms)\t\($l.median | ms) (list)\t\(if $d >= 0 then "+" else "" end)\($d | r2) ms\t\($newms) ms",
                       breach: ($d > $newms)}
                  else {row: "\($r.fixture)\t\($r.name)\t\($r.median | ms)\t-\t-\t-", breach: false}
                  end
              end),
          ($C.results[] | select(.name == "fish-tab") as $t
            | cur($t.fixture; "fish-true") as $f
            | if $f == null then
                {row: "\($t.fixture)\tfish Tab (tab − true)\tn/a (no fish-true row)\t-\t-\t\($fishms) ms",
                 breach: false}
              else
                (($t.median - $f.median) * 1000) as $d
                | {row: "\($t.fixture)\tfish Tab (tab − true)\t\($d | r2)\t-\t-\t\($fishms) ms",
                   breach: ($d > $fishms)}
              end),
          # Skipped in this run, so not compared above: the command broke
          ($B.results[] | select(cur(.fixture; .name) == null)
            | {row: "\(.fixture)\t\(.name)\tmissing\t\(.median | ms) (\(.name))\t-\t-",
               breach: true}),
          (((($C.size_bytes / $B.size_bytes) - 1) * 100) as $d
            | {row: "-\tbinary size (bytes)\t\($C.size_bytes)\t\($B.size_bytes)\t\($d | r2)%\t\($sizepct)%",
               breach: ($d > $sizepct)})
        ] as $rows
        | "baseline: \($B.meta.commit)  current: \($C.meta.commit)",
          "fixture\tcommand\tcurrent\treference\tdelta\tbudget\tstatus",
          ($rows[] | "\(.row)\t\(if .breach then "BREACH" else "ok" end)")
    ' | { IFS= read -r header; printf '%s\n' "$header"; column -t -s $'\t'; }
}

if [[ -z $current ]]; then
    run_benchmarks
fi

if [[ -n $compare ]]; then
    report=$(compare_results "$compare" "$current")
    printf '%s\n' "$report"
    if [[ $report == *BREACH* ]]; then
        echo "RESULT: budget breached"
        exit 3
    fi
    echo "RESULT: within budgets"
fi
exit 0
