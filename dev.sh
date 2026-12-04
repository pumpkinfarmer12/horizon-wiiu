#!/bin/sh
# Builds, packages and runs Horizon for Wii U. Settings come from the environment or from .env
# (see .env.example); docs/building.md tells how to get the tools.
#   dev.sh check            say which tools are found
#   dev.sh packs [FOLDER]   make blocks.pack and sounds.pack from the resources Horizon prepared
#   dev.sh build [demo]     build the app and its RPX
#   dev.sh package          build it for your console: an SD card's contents in sdcard/
#   dev.sh package bare     the same without the packs, in release/: the only kind to give to others
#   dev.sh shaders          compile shaders/ again (only after changing them)
#   dev.sh card             put the packs and a config.txt on Cemu's SD card
#   dev.sh run [fast]       (re)start the app in Cemu; fast: with its recompiler
#   dev.sh pad [ms] x ly=1  hold GamePad buttons and sticks in a demo build
#   dev.sh log [pattern]    the app's own output
#   dev.sh stop             close Cemu
W=$(cd "$(dirname "$0")" && pwd)

# The environment wins over .env.
if [ -f "$W/.env" ]; then
  while IFS='=' read -r name value || [ -n "$name" ]; do
    case "$name" in ''|\#*) continue ;; *[!A-Z0-9_]*) echo ".env: can't read the line starting \"$name\"" >&2; exit 1 ;; esac
    eval "set_already=\${$name+yes}"
    [ "$set_already" = yes ] || { eval "$name=\$value"; export "$name"; }
  done < "$W/.env"
fi
# The app looks at whether these are there at all, when it is compiled.
[ -n "$HORIZON_MSA_CLIENT_ID" ] || unset HORIZON_MSA_CLIENT_ID
unset HORIZON_DEMO

if [ "$(uname)" = Darwin ]; then
  : "${CEMU:=/Applications/Cemu.app/Contents/MacOS/Cemu}" "${CEMU_DATA:=$HOME/Library/Application Support/Cemu}"
else
  : "${CEMU:=cemu}" "${CEMU_DATA:=${XDG_DATA_HOME:-$HOME/.local/share}/Cemu}"
fi
: "${CARGO_WIIU:=cargo-wiiu}" "${GLSLCOMPILER:=glslcompiler}" "${PACKS:=$W/packs}"
[ -n "$CAFE_RUSTC" ] || CAFE_RUSTC=$(rustup which --toolchain cafe rustc 2> /dev/null)
CARD="$CEMU_DATA/sdcard/wiiu/horizon"
LOG="$CEMU_DATA/log.txt"
REL="$W/horizon-wiiu/target/powerpc-nintendo-cafe/release/horizon-wiiu"

fail() { echo "dev.sh: $*" >&2; exit 1; }
need() { command -v "$1" > /dev/null 2>&1 || fail "$2 not found ($1). Set $3, or see docs/building.md."; }
need_rustc() { [ -n "$CAFE_RUSTC" ] && [ -x "$CAFE_RUSTC" ] || fail "no Rust toolchain for the Wii U. Set CAFE_RUSTC, or see docs/building.md."; }
need_packs() {
  for f in blocks.pack sounds.pack; do [ -f "$PACKS/$f" ] || fail "$PACKS/$f is missing: run \"dev.sh packs FOLDER\" first."; done
}

case "$1" in
check)
  say() { if command -v "$2" > /dev/null 2>&1; then echo "ok       $1: $2"; else echo "missing  $1${2:+: $2} ($3)"; fi; }
  say "Rust for the Wii U" "$CAFE_RUSTC" CAFE_RUSTC
  say "cargo-wiiu" "$CARGO_WIIU" CARGO_WIIU
  say "Cemu, to run it here" "$CEMU" CEMU
  say "glslcompiler, to change shaders" "$GLSLCOMPILER" GLSLCOMPILER
  for f in blocks.pack sounds.pack; do [ -f "$PACKS/$f" ] && echo "ok       $PACKS/$f" || echo "missing  $PACKS/$f (dev.sh packs)"; done
  echo "sign-in  $([ -n "$HORIZON_MSA_CLIENT_ID" ] && echo "an app ID is built in" || echo "no app ID built in; config.txt can have one")" ;;
packs)
  from="${2:-$HORIZON_RESOURCES}"
  [ -n "$from" ] || fail "which resources? dev.sh packs FOLDER, or set HORIZON_RESOURCES (docs/building.md)."
  [ -d "$from" ] || fail "$from isn't a folder."
  from=$(cd "$from" && pwd); mkdir -p "$PACKS" && PACKS=$(cd "$PACKS" && pwd)
  cd "$W/horizon-wiiu-prepare" && cargo run --release -- "$from" "$PACKS/blocks.pack" ;;
build)
  need_rustc; need "$CARGO_WIIU" cargo-wiiu CARGO_WIIU
  cd "$W/horizon-wiiu" || exit 1
  [ "$2" = demo ] && export HORIZON_DEMO=1
  RUSTC="$CAFE_RUSTC" cargo +nightly build --release --target powerpc-nintendo-cafe || exit 1
  python3 "$W/tools/espresso-atomics.py" "$REL.elf" && python3 "$W/tools/hide-home.py" "$REL.elf" \
    && "$CARGO_WIIU" wiiu rpx "$REL.elf" > /dev/null || fail "the program was built, but not made into an RPX"
  echo "built $REL.rpx, $(($(wc -c < "$REL.rpx"))) bytes" ;;
package)
  # The packs are Mojang's files. A build for others goes into release/ and has none.
  if [ "$2" = bare ]; then OUT="$W/release"; else OUT="$W/sdcard"; need_packs; fi
  need_rustc
  "$0" build || exit 1
  SD="$OUT/wiiu"; mkdir -p "$SD/apps/horizon" "$SD/horizon"
  python3 "$W/package/art.py" "$W/package" || exit 1
  "$CARGO_WIIU" wiiu wuhb "$REL.rpx" "$SD/apps/horizon/horizon.wuhb" --name Horizon --icon "$W/package/icon.png" \
    --tv-image "$W/package/tv.png" --drc-image "$W/package/gamepad.png" || exit 1
  cp "$W/horizon-wiiu/src/config.txt" "$SD/horizon/" || exit 1
  [ "$2" = bare ] || cp "$PACKS/blocks.pack" "$PACKS/sounds.pack" "$SD/horizon/" || exit 1
  cp "$W/package/READ ME.txt" "$W/package/MICROSOFT SIGN-IN.txt" "$OUT/" || exit 1
  CAFE_RUSTC="$CAFE_RUSTC" python3 "$W/tools/licenses.py" "$OUT/LICENSES.txt" || exit 1
  [ "$2" = bare ] || echo "For your own console only: the packs in sdcard/ are made of Mojang's files." ;;
shaders)
  need "$GLSLCOMPILER" "CafeGLSL's glslcompiler" GLSLCOMPILER
  for s in terrain:terrain dynamic:dynamic dynamic:dynamic_blocks hud:hud ui:ui; do
    "$GLSLCOMPILER" -vs "$W/shaders/${s%:*}.vert" -ps "$W/shaders/${s#*:}.frag" -o "$W/horizon-wiiu/src/${s#*:}.gsh" || exit 1
  done ;;
card)
  need_packs; mkdir -p "$CARD" || exit 1
  cp "$PACKS/blocks.pack" "$PACKS/sounds.pack" "$CARD/" || exit 1
  [ -f "$CARD/config.txt" ] || cp "$W/horizon-wiiu/src/config.txt" "$CARD/"
  echo "$CARD is ready" ;;
run)
  need "$CEMU" Cemu CEMU
  [ -f "$REL.rpx" ] || fail "nothing built yet: dev.sh build"
  [ -f "$CARD/blocks.pack" ] || fail "no packs on Cemu's SD card: dev.sh card"
  pkill -x Cemu; sleep 1; rm -f "$LOG"
  # Cemu 2.6's recompiler gets some of our code wrong (comparisons made of carries), so things
  # break that work on a console; the interpreter is right. "run fast" is for timing only.
  mode=--force-interpreter; [ "$2" = fast ] && mode=
  # (Writing to a socket the other side closed would kill Cemu; a console only says so.)
  nohup python3 -c 'import os,signal,sys; signal.signal(signal.SIGPIPE, signal.SIG_IGN); os.execvp(sys.argv[1], sys.argv[1:])' \
    "$CEMU" $mode -g "$REL.rpx" > "${TMPDIR:-/tmp}/cemu-out.txt" 2>&1 & ;;
pad) # pad [ms] names...: plays the GamePad in a demo build (see main.rs)
  shift; case "$1" in [0-9]*) ;; *) set -- 100 "$@" ;; esac
  echo "$(date +%s)$$ $*" > "$CARD/pad.txt"; sleep 0.3 ;;
log) grep -a -o '\[OSConsole\].*' "$LOG" | sed 's/\[OSConsole\] //' | grep -a -- "${2:-.}" ;;
stop) pkill -x Cemu; echo stopped ;;
*) sed -n 2,14p "$0" ;;
esac
