#!/bin/sh
# Tries the Android library on this PC, without a phone. Usage: test/pc.sh <folder for pictures>
set -e
out=$(realpath -m "${1:-/tmp/island}"); cd "$(dirname "$0")/.."
cargo build --manifest-path rust/Cargo.toml
mkdir -p rust/target/try
javac -d rust/target/try app/java/local/cricket/island/Core.java test/Try.java
java -Djava.awt.headless=true -cp rust/target/try local.cricket.island.Try rust/target/debug/libisland.so "$out"
