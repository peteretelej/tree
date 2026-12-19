#!/usr/bin/env bash
set -euo pipefail

if (( $# < 2 || $# > 3 )); then
    echo 'Usage: bash smoke/run.sh NEW_DIRECTORY CANDIDATE [BASE]' >&2
    exit 2
fi

suite=$(realpath "$(dirname "$0")")
mkdir -- "$1"
out=$(realpath "$1")
engine=${CONTAINER_ENGINE:-docker}
image=docker.io/library/rust@sha256:e8e9a26557403bec5a37ba8b0c3f57ec0992f984ade7dee820071ab418a86b85
cli="$out/smokepod"
if [[ -n ${SMOKEPOD:-} ]]; then
    cp -- "$SMOKEPOD" "$cli"
else
    curl --fail --silent --show-error --location --proto '=https' --max-time 90 --retry 2 \
        https://github.com/peteretelej/smokepod/releases/download/v1.3.0/smokepod_linux_amd64 -o "$cli"
fi
echo "d6b2607cdc33cea037b073ab4f015a757da21cb924378907585103b3c48aedb4  $cli" | sha256sum --check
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

observe() {
    local group=$1 role=$2 status=0
    local dir="$out/$group/$role"
    mkdir "$dir"
    install -m 0755 -- "$out/$role/tree" "$dir/tree"
    timeout 180 "$engine" run --rm --network none --read-only --security-opt=no-new-privileges \
        --cap-drop=ALL --cap-add=SETUID --cap-add=SETGID --pids-limit=128 --memory=1g \
        --tmpfs /tmp:exec,nosuid,nodev,size=512m --tmpfs /fixtures:nosuid,nodev,size=2m,mode=0755 \
        -v "$suite:/smoke:ro" -v "$cli:/smokepod:ro" -v "$dir/tree:/tree:ro" \
        "$image" bash -ec '
            if [[ $1 == linux ]]; then
                bash /smoke/linux/fixtures.sh
                cd /smoke/linux
            else
                cd /smoke
            fi
            exec setpriv --reuid=65534 --regid=65534 --clear-groups \
                /smokepod check --suite . --target /tree --json
        ' bash "$group" > "$dir/check.json" 2> "$dir/check.log" || status=$?
    echo "$status" > "$dir/status"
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
python3 "$suite/grade.py" "$out/core" "${compare[@]}"
python3 "$suite/grade.py" "$out/linux" --suite "$suite/linux" "${compare[@]}"

verdict() {
    local value=pass
    for group in core linux; do
        if [[ $(<"$out/$group/$1") != pass ]]; then
            value=fail
        fi
    done
    echo "$1=$value"
    if [[ -n ${GITHUB_OUTPUT:-} ]]; then
        echo "$1=$value" >> "$GITHUB_OUTPUT"
    elif [[ $value == fail ]]; then
        result=1
    fi
}

result=0
verdict correctness
if (( $# == 3 )); then
    verdict regression
fi
exit "$result"
