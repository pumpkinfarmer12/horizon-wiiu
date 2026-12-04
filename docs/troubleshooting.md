# Troubleshooting

## Building

| What you see | What it is |
| --- | --- |
| `no Rust toolchain for the Wii U` | [Building, step 1](building.md#1-rust-for-the-wii-u). `rustup toolchain list` should have `cafe`, or set `CAFE_RUSTC` |
| `error: no such command: +nightly` | Another `cargo` comes before rustup's on the `PATH` |
| `cargo-wiiu not found` | Install it, or set `CARGO_WIIU` |
| `no prepared game resources at …` | The folder isn't what `horizon-prepare` wrote. It ends in `.local/horizon-client/26.3` |
| `too many atomics: make espresso_stubs larger` | The app has grown: raise the size of `espresso_stubs` in `horizon-wiiu/src/sys.rs` |
| `warning: your user name … is still in …` | Look where, before you give the build to anybody |

## On the console

| What you see | What to do |
| --- | --- |
| Horizon can't find its game data | `blocks.pack` belongs in `wiiu/horizon/` on the card |
| It stops right after an update | Replace `blocks.pack` too: it belongs to the app's version |
| No sound | `sounds.pack` is missing |
| A server refuses an unverified name | It is in online mode: [sign-in](configuration.md#microsoft-sign-in) |
| "Mojang hasn't approved this app yet" | Your app ID is still waiting for Mojang |
| It is slow | Lower the render distance under Options, Video Settings, and join again |
| It hangs | Hold POWER for four seconds. The next start keeps that run's log as `log-before.txt` |

`wiiu/horizon/log.txt` and `crash.txt` tell what happened. They go well with a bug report, but read them first: the
reason a server gave for closing the connection can have your name in it. Never attach `account.dat` or `config.txt`.
