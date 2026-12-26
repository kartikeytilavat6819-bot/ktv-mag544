# Builds ktv-lane.so for the box, with the same tools as ktv-ui/build.sh
set -eo pipefail; cd "$(dirname "$0")"; export CARGO_TARGET_DIR="${T:-$PWD/target}"
# zig from "pip install ziglang", if it is there
Z=$("${PYTHON:-python}" -c "import os, ziglang; print(os.path.join(os.path.dirname(ziglang.__file__), 'zig.exe' if os.name == 'nt' else 'zig').replace(os.sep, '/'))" 2>/dev/null) && export CARGO_ZIGBUILD_ZIG_PATH="$Z"
RUSTFLAGS="-C target-cpu=cortex-a35" cargo zigbuild --release --target armv7-unknown-linux-gnueabihf.2.31
cp "$CARGO_TARGET_DIR/armv7-unknown-linux-gnueabihf/release/libktv_lane.so" ktv-lane.so
