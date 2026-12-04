# Horizon for Wii U

A Minecraft: Java Edition 26.3 client for the Wii U, written in Rust. It joins ordinary Java Edition servers and
draws the game on the TV and the GamePad. It is a port of [Horizon](https://playhorizon.dev), the Java game rewritten
in Rust: the protocol and world code are Horizon's, and the renderer, controls, sound, menus and system code are new.

> **Not an official Minecraft product. Not approved by or associated with Mojang, Microsoft or Nintendo.**
> This repository has no Minecraft code, textures, sounds or other game files, and none may be added. You make the
> data the app needs from your own copy of Minecraft: Java Edition.

## State

| | |
| --- | --- |
| Playing on servers | Works, on a real console and in Cemu. Building, fighting, containers, creative, books, maps, advancements, vehicles, the three dimensions, sound |
| Servers behind Velocity | Works, also switching between them |
| Online-mode servers (Microsoft sign-in) | Written, but only ever tested against a local stand-in. It needs an app ID of your own that Mojang has approved: [configuration](docs/configuration.md) |
| Single player | Not there |
| Also missing | Recipe book, capes, armour trims and dyed leather, server resource packs, custom fonts, End credits, deleting chat messages, checking other players' chat signatures |

It has been played on few consoles. Expect rough edges.

## What you need

To play:

- a Wii U with [Aroma](https://aroma.foryour.cafe),
- your own Minecraft: Java Edition, with 26.3 played once from the launcher,
- a server for 26.3.

To build, also a computer with the tools in [docs/building.md](docs/building.md). **One of them can't be downloaded
ready to use:** the Rust standard library for the Wii U needs changes that aren't part of this repository.
[That page](docs/building.md#1-rust-for-the-wii-u) says which and why.

## Quick start

```sh
cp .env.example .env             # optional settings
./dev.sh check                   # which tools are found
./dev.sh packs /path/to/horizon/.local/horizon-client/26.3
./dev.sh package
```

Then copy the two folders from `sdcard/wiiu` to the card as [READ ME.txt](package/READ%20ME.txt) says. **Don't replace
the card's whole `wiiu` folder: Aroma is in it.** The same file has the controls.

## Documentation

- [Building](docs/building.md): tools, game data, building, packaging
- [Configuration](docs/configuration.md): `config.txt`, environment variables, Microsoft sign-in
- [Development](docs/development.md): how the code is laid out, testing, running in Cemu
- [Troubleshooting](docs/troubleshooting.md)
- [Contributing](CONTRIBUTING.md) and [security](SECURITY.md)

## Credits and license

- [Horizon](https://playhorizon.dev) by Ludovic Marie and the Horizon contributors, under the MIT license. The parts
  used are in [`vendor/horizon`](vendor/horizon/README.md), with its license.
- [cafe-sys and the Rust port to the Wii U](https://github.com/rust-wiiu), and
  [CafeGLSL](https://github.com/Exzap/CafeGLSL), which compiled the shaders.
- Everything else that is linked in: [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

The code written for this port is under the [MIT license](LICENSE) too. It doesn't cover Minecraft, nor the packs you
make from your own copy of it.

Minecraft is a trademark of Mojang Synergies AB. Wii U is a trademark of Nintendo.
