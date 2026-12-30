# Tao Feng: Fist of the Lotus for OpenKumite (alpha)

Play **Tao Feng: Fist of the Lotus** in [OpenKumite](https://github.com/openkumite/openkumite) with your own disc (Xbox,
Europe). This is a pak builder: a plugin that OpenKumite downloads apart from the engine. It makes the game's pak on your
device and contains no game data. Keep the pak for your own use.

The [converter](https://github.com/openkumite/ok_tao_feng_converter) supplies the models, motions, scripts, pictures and
sound. The game runs as a Rust WebAssembly module inside OpenKumite, without a BIOS or an emulator.

## Build and play

Download `tao_feng.builder` from the [releases](https://github.com/openkumite/ok_tao_feng_pak_builder/releases) and add it
in OpenKumite under **Game data → Pak builders** as a file. Then choose your disc: an ISO, or a ZIP or 7z of one, which needs 8 GB of free space for a while. The pak is about 700 MB, or
440 MB without the music, and takes about a minute to make from an ISO.

From source, with stable Rust and `sh`:

```sh
rustup target add wasm32-wasip1
mkdir -p out
cargo run --locked --release -- tao_feng out/tao_feng.pak --tao_feng "/path/to/Tao Feng.iso"
openkumite out/tao_feng.pak
```

Add `--without tao_feng/music` to leave the music out.

## The game

All 13 fighters in both costumes and all 13 arenas, in five modes: **VS CPU**, **VS PLAYER** on one computer,
**PRACTICE** (the other fighter stands still and recovers), **WATCH** (the computer against itself) and **MOTION GALLERY**.
A match is the first to two rounds of 60 seconds.

| Action | Solo keyboard | Pad |
| --- | --- | --- |
| Left punch, right punch | U, I | 1, 2 |
| Left kick, right kick | J, K | 3, 4 |
| Another strike | Forward, Down or Back with a button | the same |
| Go on with the strike's chain | the same button again | the same |
| Throws | U + J, I + K, J + K | 1 + 3, 2 + 4, 3 + 4 |
| Chi attack, for a third of the blue bar | U + I, also with Forward or Down | 1 + 2 |
| Rush | a button while running | the same |
| Guard high and middle | hold Back | the same |
| Guard middle and low | hold Down + Back | the same |
| Sidestep | Up, Down | the same |
| Pause, with this list | Enter | Start |

Forward is towards the opponent, and from afar it is a run. Throws hold a guard. Clothes and skin show the damage, and a
heavy fall breaks what stands near.

## What the alpha covers

From the disc's scripts: each strike's chain with its speeds, slides, blows, strength, limb and what knocks down, the
three throws of each fighter on each other one, reactions, falls and chi motions. This pak's own rules:

- Where a blow lands, and how high, is measured on its motion. Its height decides which guard holds.
- The buttons, health, chi, damage of a throw (all three alike) and the computer's play.
- The light of a chi attack is a plain ball, the same for everyone.
- How far one can walk is measured on the disc's collision. One can walk through thin posts. Fighters do not hit walls.
- How fast one walks, and which sounds go with what.

Missing: jumps and air fights, damage to single limbs, the second stances, attacks off walls and poles, deflecting,
combinations of buttons beyond a strike's own chain, the disc's chi effects, the quest, movies, the other four languages,
settings, saves and online play.

## Development

- `src/lib.rs` is the builder, as a command line and as OpenKumite's module. `src/room.rs` measures the arenas.
- `game/src/`: `model.rs` reads the GLBs, `moves.rs` plays the scripts through, `fight/mod.rs` has the rules, `cpu.rs` the
  computer's pad, `view.rs` the camera, `ui.rs` the screens.
- `game/src/fight/guest.rs` is a fighter for [Cross-fight](https://github.com/openkumite/ok_crossfight_pak_builder), with
  the chi attacks of `chi.rs`, throws, both stances, wall attacks, jumps and limb damage. Its test plays every fighter
  with `OK_TAO_FENG_ASSETS` naming the folder of an unpacked pak's `assets`.
- `sh check.sh` runs formatting, Clippy and the tests. These variables add a build with and without music, every fighter
  and clip, a match in every arena, and pictures from the engine:

```sh
TAO_FENG_DISC="/path/to/Tao Feng.iso" OK_TAO_FENG_PAK="$PWD/out/tao_feng.pak" \
OPENKUMITE="/path/to/openkumite" sh check.sh
```

- `CARGO_ARGS=--locked sh ../ok_pak_common/build_module.sh . out` makes `out/tao_feng.builder`, with
  [ok_pak_common](https://github.com/openkumite/ok_pak_common) beside this folder. A tag `vX.Y.Z` releases it.

[MIT](LICENSE). Based on the [Budokai 3 builder](https://github.com/openkumite/ok_budokai3_pak_builder). Unofficial, not
affiliated with the makers or publishers of Tao Feng: Fist of the Lotus. It belongs to its owners.
