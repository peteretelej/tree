#!/usr/bin/env bash
set -euo pipefail

runner=$(realpath "$(dirname "$0")")
suite=$runner
if [[ ${1:-} == --candidate-suite ]]; then
    if (( $# != 3 )); then
        echo 'Usage: bash smoke/run.sh --candidate-suite NEW_DIRECTORY SOURCE' >&2
        exit 2
    fi
    shift
    suite="$2/smoke"
    # The proposed checkout supplies data and container fixtures only.
    links=$(find "$suite" -type l -printf x -quit)
    if [[ -n $links ]]; then
        echo "The proposed suite must not contain symbolic links." >&2
        exit 2
    fi
    suite=$(realpath "$suite")
fi

if (( $# < 2 || $# > 3 )); then
    echo 'Usage: bash smoke/run.sh [--candidate-suite] NEW_DIRECTORY CANDIDATE [BASE]' >&2
    exit 2
fi

mkdir -- "$1"
out=$(realpath "$1")
engine=${CONTAINER_ENGINE:-docker}
image=docker.io/library/rust@sha256:e8e9a26557403bec5a37ba8b0c3f57ec0992f984ade7dee820071ab418a86b85
cli="$out/smokepod"
if [[ -n ${SMOKEPOD:-} ]]; then
    cp -- "$SMOKEPOD" "$cli"
else
    curl --fail --silent --show-error --location --proto '=https' --max-time 90 --retry 2 \
        https://github.com/peteretelej/smokepod/releases/download/v1.4.0/smokepod_linux_amd64 -o "$cli"
fi
echo "73575a94e8edc347b4647a81ca8e507b69ac3a3fb88e45b128a1e7c557d38813  $cli" | sha256sum --check
chmod 755 "$cli"
export PATH="$out:$PATH"
"$cli" --version

stage() {
    local source binary
    source=$(realpath "$2")
    binary="$out/$1/tree"
    mkdir "$out/$1"
    if [[ -d "$source" ]]; then
        # Only binary bytes cross back from the build. Keep build logs out of workflow commands.
        "$engine" run --rm --security-opt=no-new-privileges --cap-drop=ALL \
            --pids-limit=256 --memory=2g -v "$source:/src:ro" -w /src "$image" \
            timeout --kill-after=10s 8m bash -ec '
                trap "cargo clean --target-dir /build >&2" EXIT
                cargo build --locked --release --bin tree --target-dir /build --jobs 2 >&2
                cat /build/release/tree
            ' > "$binary" 2> "$out/$1/build.log" || {
                echo "Build failed for $1. See $out/$1/build.log" >&2
                exit 2
            }
    else
        cp -- "$source" "$binary"
    fi
    sha256sum "$binary"
}

# Keep the bounded tmpfs mounted while a separate container prepares it. Once
# preparation exits, only the unprivileged observer can access the fixtures.
observe_linux() (
    local volume observer
    volume=$("$engine" volume create --opt type=tmpfs --opt device=tmpfs \
        --opt o=size=2m,nosuid,nodev,mode=0755 "smokepod-$(cat /proc/sys/kernel/random/uuid)") || exit 2
    observer=
    trap 'if [[ -n $observer ]]; then "$engine" rm -f "$observer" >&2; fi
          "$engine" volume rm "$volume" >&2' EXIT
    observer=$("$engine" run -d "${sandbox[@]}" "${inputs[@]}" \
        -v "$volume:/fixtures:nocopy" --user 65534:65534 -w /smoke/linux "$image" sleep 360) || exit 2
    timeout 120 "$engine" run --rm "${sandbox[@]}" --cap-add=SETUID --cap-add=SETGID \
        -v "$volume:/fixtures:nocopy" -v "$suite:/smoke:ro" "$image" \
        bash /smoke/linux/fixtures.sh >&2 || exit 2
    timeout 180 "$engine" exec "$observer" "${check[@]}"
)

observe() {
    local group=$1 role=$2 status=0
    local dir="$out/$group/$role"
    mkdir "$dir"
    install -m 0755 -- "$out/$role/tree" "$dir/tree"
    local sandbox=(--network none --read-only --security-opt=no-new-privileges
        --cap-drop=ALL --pids-limit=128 --memory=1g --tmpfs /tmp:exec,nosuid,nodev,size=512m)
    local inputs=(-v "$suite:/smoke:ro" -v "$cli:/smokepod:ro" -v "$dir/tree:/tree:ro")
    local check=(/smokepod check --suite . --target /tree --json --summary)
    if [[ $group == linux ]]; then
        observe_linux > "$dir/check.json" 2> "$dir/check.log" || status=$?
    else
        timeout 180 "$engine" run --rm "${sandbox[@]}" "${inputs[@]}" -w /smoke \
            --user 65534:65534 "$image" "${check[@]}" \
            > "$dir/check.json" 2> "$dir/check.log" || status=$?
    fi
    echo "$status" > "$dir/status"
    if (( status != 0 )); then
        echo "SmokePod $group/$role (exit $status). See $group/$role/check.log" >&2
        # Allow for the 32 KiB summary and its footer. Keep engine diagnostics in the log.
        tail -c 34K "$dir/check.log" | awk '
            /^Smokepod / { summary = 1 }
            summary && !/::|##\[/ { print }
            /See the JSON report for details\.$/ { summary = 0 }
        ' >&2
    fi
}

stage candidate "$2"
compare=()
if (( $# == 3 )); then
    stage base "$3"
    compare=(--compare)
fi

for group in core linux; do
    mkdir "$out/$group"
    observe "$group" candidate
    if (( $# == 3 )); then
        observe "$group" base
    fi
done
python3 -I "$runner/grade.py" "$out/core" --suite "$suite" "${compare[@]}"
python3 -I "$runner/grade.py" "$out/linux" --suite "$suite/linux" "${compare[@]}"

verdict=correctness
if (( $# == 3 )); then
    verdict=regression
fi
for group in core linux; do
    [[ $(<"$out/$group/$verdict") == pass ]] || exit 1
done
