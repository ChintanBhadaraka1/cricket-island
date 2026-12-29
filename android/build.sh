#!/bin/bash
# Builds the APK with only the tools of the Android SDK and NDK, without Gradle.
# Usage: ANDROID_HOME=... android/build.sh <arm64|arm32|x86_64> <file.apk>
# KEYSTORE, KEY_ALIAS and KEY_PASS choose the signing key. Without them the APK gets a throw-away key for tests.
set -euo pipefail
abi=$1; out=$(realpath -m "$2"); cd "$(dirname "$0")"
api=26; target=36
sdk=${ANDROID_HOME:?set ANDROID_HOME}
tools=$(ls -d "$sdk"/build-tools/*/ | sort -V | tail -1)
jar=$sdk/platforms/android-$target/android.jar
ndk=${ANDROID_NDK_HOME:-$(ls -d "$sdk"/ndk/*/ | sort -V | tail -1)}
clang=$(echo "$ndk"/toolchains/llvm/prebuilt/*/bin)
case $abi in
  arm64) triple=aarch64-linux-android; cc=$clang/$triple$api-clang; folder=arm64-v8a; code=2 ;;
  arm32) triple=armv7-linux-androideabi; cc=$clang/armv7a-linux-androideabi$api-clang; folder=armeabi-v7a; code=1 ;;
  x86_64) triple=x86_64-linux-android; cc=$clang/$triple$api-clang; folder=x86_64; code=3 ;;
  *) echo "Unknown processor: $abi"; exit 1 ;;
esac
version=$(sed -n 's/^version = "\(.*\)"/\1/p' rust/Cargo.toml | head -1)
IFS=. read -r a b c <<< "$version"

var=$(echo "$triple" | tr 'a-z-' 'A-Z_')
export "CARGO_TARGET_${var}_LINKER=$cc"
# Phones with pages of 16 KB need the page size. The rest keeps the library small.
export "CARGO_TARGET_${var}_RUSTFLAGS=-Clink-arg=-Wl,-z,max-page-size=16384 -Clink-arg=-Wl,--icf=safe -Cforce-unwind-tables=no"
ICU4X_DATA_DIR=$(./small-data.py); export ICU4X_DATA_DIR
cargo build --locked --release --manifest-path rust/Cargo.toml --target "$triple"

w=rust/target/apk-$abi; rm -rf "$w"; mkdir -p "$w/classes" "$w/gen" "$w/lib/$folder" "$(dirname "$out")"
"$tools/aapt2" compile --dir app/res -o "$w/res.zip"
"$tools/aapt2" link -o "$w/app.apk" -I "$jar" --manifest app/AndroidManifest.xml --java "$w/gen" \
  --min-sdk-version $api --target-sdk-version $target \
  --version-name "$version" --version-code $(((a * 10000 + b * 100 + c) * 10 + code)) "$w/res.zip"
javac -Xlint:-options -source 11 -target 11 -classpath "$jar" -d "$w/classes" $(find app/java "$w/gen" -name '*.java')
"$tools/d8" --release --min-api $api --lib "$jar" --output "$w" $(find "$w/classes" -name '*.class')
cp "rust/target/$triple/release/libisland.so" "$w/lib/$folder/"
(cd "$w" && zip -q -9 app.apk classes.dex "lib/$folder/libisland.so")
"$tools/zipalign" -f -p 4 "$w/app.apk" "$w/aligned.apk"
if [ -z "${KEYSTORE:-}" ]; then
  KEYSTORE=$PWD/rust/target/test.keystore; KEY_ALIAS=test; export KEY_PASS=android
  [ -f "$KEYSTORE" ] || keytool -genkeypair -keystore "$KEYSTORE" -alias test -storepass android -keypass android \
    -keyalg RSA -keysize 2048 -validity 10000 -dname "CN=Cricket Island test"
fi
"$tools/apksigner" sign --ks "$KEYSTORE" --ks-key-alias "$KEY_ALIAS" --ks-pass env:KEY_PASS --out "$out" "$w/aligned.apk"
"$tools/apksigner" verify "$out"
ls -l "$out" "$w/lib/$folder/libisland.so" "$w/classes.dex"
