# Tests on this computer, then the program for the box (needs: rustup target add aarch64-unknown-linux-musl)
set -e; cd "$(dirname "$0")"; mkdir -p target; X="$PWD/target/ktv-stream.exe"
rustc --edition 2021 -O ktv-stream.rs -o "$X"
t() { "${PYTHON:-python}" -X utf8 test.py "$X" $1; }
t film & f=$!; t rest & wait $!; wait $f
rustc --edition 2021 -O -C panic=abort -C strip=symbols --target aarch64-unknown-linux-musl -C linker=rust-lld -C link-self-contained=yes ktv-stream.rs -o ktv-stream
