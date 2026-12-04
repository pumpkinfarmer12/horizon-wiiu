# Horizon for Wii U

Play Minecraft: Java Edition 26.3 on your Wii U. Join normal Java servers, on the TV or the GamePad.

**Works:** building, fighting, inventories, chests and crafting, creative mode, books, maps, advancements, boats and
minecarts, the Nether and the End, sound, and servers with a lobby (Velocity).

**Doesn't work yet:** single player, the recipe book, capes, server resource packs.

**Most public servers need a Microsoft sign-in.** It is built in, but you have to
[set it up once](docs/configuration.md#microsoft-sign-in), and nobody has tried it with a real account yet. Servers
with `online-mode=false` work right away.

## What you need

- A Wii U with [Aroma](https://aroma.foryour.cafe) and about 450 MB free on its SD card
- Minecraft: Java Edition. Play 26.3 once from the official launcher, so its files are on your computer
- A Mac or Linux computer, with [Rust](https://rustup.rs), Git and Python 3 ([Windows](docs/building.md#windows))

## Build it

```sh
git clone https://github.com/pumpkinfarmer12/horizon-wiiu.git
cd horizon-wiiu
./build.sh
```

This fetches everything else it needs, reads the textures and sounds from your Minecraft, and builds the app. It takes
a few minutes.

## Install it

1. Copy `sdcard/wiiu/apps/horizon` into `wiiu/apps` on the SD card.
2. Copy `sdcard/wiiu/horizon` into `wiiu` on the SD card.
3. Start Horizon from the Wii U Menu, then choose Multiplayer and Add Server.

**Don't replace the card's whole `wiiu` folder.** Aroma is in there.

To update, run `git pull` and `./build.sh`, then copy `horizon.wuhb` and both `.pack` files again.

## Controls

| Button | Does | Button | Does |
| --- | --- | --- | --- |
| Left stick | Walk | Right stick | Look |
| A | Jump | B | Sneak |
| ZR | Attack, dig | ZL | Use, place |
| L / R | Change hotbar slot | X | Inventory |
| + | Menu | - | Chat |

You can change them in the game's options. [All controls](package/READ%20ME.txt)

## Help

- [Something doesn't work](docs/troubleshooting.md)
- [Settings and signing in](docs/configuration.md)
- [More about building](docs/building.md)
- [Working on the code](docs/development.md) and [contributing](CONTRIBUTING.md)

## Credits

Made from [Horizon](https://playhorizon.dev), Minecraft rewritten in Rust, by Ludovic Marie and the Horizon
contributors. It runs on the Wii U thanks to [rust-wiiu](https://github.com/rust-wiiu).
[Everything else it uses](THIRD_PARTY_NOTICES.md). [MIT license](LICENSE).

Not an official Minecraft product. Not approved by or associated with Mojang, Microsoft or Nintendo. The `.pack` files
you build contain Mojang's work, so keep them to yourself.
