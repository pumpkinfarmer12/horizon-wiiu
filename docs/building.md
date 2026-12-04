# Building

Built and tested on macOS (Apple silicon). `dev.sh` and the tools avoid macOS-only commands, but nobody has tried
them on Linux yet. On Windows use WSL.

You need [rustup](https://rustup.rs) (its `cargo` first on the `PATH`), a stable and a nightly toolchain, and
Python 3. Then:

| For | Tool |
| --- | --- |
| the app | Rust for the Wii U (1) and `cargo-wiiu` (2) |
| the game data | Horizon's `horizon-prepare`, a JDK 25 and your own Minecraft (3) |
| running it on the computer | [Cemu](https://cemu.info) 2.6 |
| changing shaders | [CafeGLSL](https://github.com/Exzap/CafeGLSL)'s `glslcompiler`. The compiled ones are in the repository |

`./dev.sh check` says what is found. Put paths it doesn't find in `.env` (see [`.env.example`](../.env.example)).

## 1. Rust for the Wii U

The target is `powerpc-nintendo-cafe` of the [rust-wiiu/rust](https://github.com/rust-wiiu/rust) fork, branch
`powerpc-nintendo-cafe`, which has a standard library for the console's system. Build it as its documentation says
and link it into rustup as `cafe`:

```sh
rustup toolchain link cafe /path/to/rust/build/host/stage1
```

**The fork as it is isn't enough.** This app was developed with local changes to its standard library. They aren't
here: they were written with an AI model's help for private use, and the Rust project's contribution rules don't
allow passing such changes on. The app needs a standard library in which

- a program can have hundreds of thread-local variables (the system has 16 slots a thread, and the fork used one
  for each variable),
- a new thread starts with no thread-local values from the thread whose memory it got,
- threads calculate with IEEE floating point (the system starts them with subnormal numbers turned off),
- threads have a 2 MiB stack unless they ask for another,
- `std::process::exit` and aborting end the program instead of only freezing the thread,
- new TCP sockets have window scaling and larger buffers, without which chunks arrive slowly.

Cemu also needs the compiler's `crbits` feature off for this target, for it doesn't know the instructions. Later
versions of the fork may have some of this. If you get the app running with one, please say so in an issue.

## 2. cargo-wiiu

```sh
cargo install cargo-wiiu
```

It gives programs a main thread stack of 64 KiB (`stack_size: 0x10000` in its `src/rpl.rs`, at version `e2ad73e`).
This app needs 1 MiB: build cargo-wiiu from [its source](https://github.com/rust-wiiu/cargo-wiiu) with `0x100000`
there. With too small a stack the app crashes in odd places.

## 3. The game data

The app reads two files that you make from your own game: `blocks.pack` (models, textures, language, shapes) and
`sounds.pack`. **They are made of Mojang's files. Never share them or add them to the repository.**

First Horizon's own preparation. This port was made from the copy of Horizon at
<https://github.com/shopifygav222/horizon-pocket-edition-ios>, commit `602de37c215ea2c0d20cd8e5c0ca0a84f65d89f4`.
Other versions may write other files. You need Minecraft 26.3 played once from the official launcher, the 26.3
`server.jar` from minecraft.net, and a JDK 25.

```sh
git clone https://github.com/shopifygav222/horizon-pocket-edition-ios.git horizon
cd horizon
git checkout 602de37c215ea2c0d20cd8e5c0ca0a84f65d89f4
cargo run --release -p horizon-prepare -- --prepare --complete --server-jar /path/to/server.jar
```

`--minecraft-dir` and `--java-home` say where the game and Java are if it doesn't find them. The result is about
700 MB in `.local/horizon-client/26.3`. Then, in this repository:

```sh
./dev.sh packs /path/to/horizon/.local/horizon-client/26.3
```

That writes `packs/blocks.pack` (about 60 MB) and `packs/sounds.pack` (about 360 MB).

## 4. The app

```sh
./dev.sh build          # horizon-wiiu/target/powerpc-nintendo-cafe/release/horizon-wiiu.rpx
./dev.sh package        # sdcard/: everything for your own console's SD card
./dev.sh package bare   # release/: without the packs, for others
```

`build` does two things to the program after compiling it. `tools/espresso-atomics.py` works around a fault of the
console's processor in atomic operations: without it the app hangs on a console now and then, but not in Cemu.
`tools/hide-home.py` takes the paths of your folders out, which the compiler puts into panic messages.

`package` also writes `LICENSES.txt`, which has to go with a build that you give to others.
`blocks.pack` and the app belong together: after changing the format, make both again.
