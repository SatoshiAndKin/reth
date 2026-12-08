#!/usr/bin/env bash
set -euo pipefail

if [[ $# != 1 || ! -f $1 || ! -x $1 ]]; then
    echo "Usage: make build-pgo PGO_WORKLOAD=/path/to/executable-training-script" >&2
    exit 2
fi
workload="$(cd "$(dirname "$1")" && pwd -P)/$(basename "$1")"

profile=${PROFILE:-release}
target=$(rustc -vV | sed -n 's/^host: //p')
case "$target" in
    *-linux-* | *-apple-darwin) ;;
    *)
        echo "PGO requires a native Linux or macOS toolchain (found: $target)." >&2
        exit 2
        ;;
esac

profdata="$(rustc --print sysroot)/lib/rustlib/$target/bin/llvm-profdata"
if [[ ! -x $profdata ]]; then
    echo "Install llvm-profdata for the active Rust toolchain: rustup component add llvm-tools-preview" >&2
    exit 2
fi

target_root="${CARGO_TARGET_DIR:-target}/pgo"
mkdir -p "$target_root"
target_root="$(cd "$target_root" && pwd -P)"
run_dir=$(mktemp -d "$target_root/run.XXXXXXXX")
raw_dir="$run_dir/raw"
mkdir "$raw_dir"
trap 'rm -rf -- "$raw_dir"' EXIT
echo "PGO build directory: $run_dir" >&2

# Cargo must create its own jobserver for native build scripts.
unset MAKEFLAGS MFLAGS

# Encode flags so the profile path may contain spaces.
separator=$'\x1f'
if [[ ${CARGO_ENCODED_RUSTFLAGS+x} ]]; then
    rustflags=$CARGO_ENCODED_RUSTFLAGS
elif [[ -n ${RUSTFLAGS:-} ]]; then
    read -r -a args <<< "${RUSTFLAGS//$'\n'/ }"
    rustflags=$(IFS="$separator"; printf '%s' "${args[*]:-}")
else
    rustflags=
fi
build_flags=(--locked --bin reth --profile "$profile" --target "$target" --target-dir "$run_dir")
if [[ ${NO_DEFAULT_FEATURES:-0} == 1 ]]; then
    build_flags+=(--no-default-features)
fi
if [[ -n ${FEATURES:-} ]]; then
    build_flags+=(--features "$FEATURES")
fi
profile_dir=$profile
if [[ $profile == dev || $profile == test ]]; then
    profile_dir=debug
fi
binary="$run_dir/$target/$profile_dir/reth"

# An explicit target keeps instrumentation out of build scripts and proc macros.
# Rustc expands response files. Native build scripts that inspect Cargo's
# rustflags cannot forward these PGO flags to an incompatible C compiler.
printf '%s\n' "-Cprofile-generate=$raw_dir" > "$run_dir/generate.rsp"
CARGO_ENCODED_RUSTFLAGS="${rustflags:+$rustflags$separator}@$run_dir/generate.rsp" \
    VERGEN_IDEMPOTENT=0 cargo build "${build_flags[@]}"
LLVM_PROFILE_FILE="$raw_dir/%m-%p.profraw" "$workload" "$binary" >&2

shopt -s nullglob
profiles=("$raw_dir"/*.profraw)
if [[ ! -e ${profiles[0]:-} ]]; then
    echo "The workload produced no LLVM profiles. Run the instrumented binary and wait for it to exit." >&2
    exit 1
fi
merged="$run_dir/reth.profdata"
"$profdata" merge -o "$merged" "${profiles[@]}"

printf '%s\n' "-Cprofile-use=$merged" > "$run_dir/use.rsp"
CARGO_ENCODED_RUSTFLAGS="${rustflags:+$rustflags$separator}@$run_dir/use.rsp" \
    VERGEN_IDEMPOTENT=0 cargo build "${build_flags[@]}"
printf '%s\n' "$binary"
