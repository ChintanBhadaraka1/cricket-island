#!/bin/sh
# Tries the Android library on this PC, without a phone. Usage: test/pc.sh <folder for pictures>
set -e
out=$(realpath -m "${1:-/tmp/island}"); cd "$(dirname "$0")/.."
ICU4X_DATA_DIR=$(./small-data.py); export ICU4X_DATA_DIR
cargo build --manifest-path rust/Cargo.toml
mkdir -p rust/target/try
javac -d rust/target/try app/java/local/cricket/island/Core.java test/Try.java
java -Djava.awt.headless=true -cp rust/target/try local.cricket.island.Try rust/target/debug/libisland.so "$out"
