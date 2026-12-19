#!/bin/sh
# Builds the engine as Android's native library for Mossgrid: libgame_engine.so for arm64-v8a and armeabi-v7a (the
# Mossgrid build and its JNI call: `--features mossgrid,arcade,android`), into OUT (default target/android-libs/<abi>/),
# which Mossgrid's app module ships (modules/game-engine/android/src/main/jniLibs/). Two jobs at a time, at low
# priority: the server is shared. Needs the Android NDK (ANDROID_NDK_HOME, default /home/dev/android/android-ndk-r27c),
# cargo-ndk and the Rust targets aarch64-linux-android and armv7-linux-androideabi.
set -e
cd "$(dirname "$0")/.."
export ANDROID_NDK_HOME="${ANDROID_NDK_HOME:-/home/dev/android/android-ndk-r27c}"
OUT="${OUT:-target/android-libs}"
CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-2}" nice -n 19 cargo ndk -t arm64-v8a -t armeabi-v7a --platform 24 -o "$OUT" \
  build --profile android --no-default-features --features mossgrid,arcade,android
ls -la "$OUT"/*/libgame_engine.so
