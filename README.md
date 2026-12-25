# Roguelike 3D

A goofy, cel-shaded 3D roguelike to play with friends, in early development. Built with
[Bevy](https://bevy.org) 0.20 in Rust. What it should become is in the
[design](docs/design.md), and its vocabulary in the [glossary](GLOSSARY.md).

Right now it is a skating playground:

    cargo run

| Key | |
|---|---|
| WASD | Skate |
| Space | Jump. Hold it next to a wall to ride, let go to leap off |
| Mouse, left click | Aim, shoot |
| T | Start or stop the slimes |
| Esc | Free the mouse |
| R | Restart after dying |

## Where things are

| File | What it does |
|---|---|
| `src/skate.rs` | How the Skater moves. The numbers that decide the feel are at the top |
| `src/playground.rs` | Ramps, quarter-pipes and walls |
| `src/ground.rs` | Collision queries shared by everything that moves |
| `src/player.rs` | Input, the player's model, camera |
| `src/enemy.rs` | Slimes, spawning, difficulty over time |
| `src/combat.rs` | Shots, damage, on-hit and on-kill effects |
| `src/items.rs` | Items and how they stack |
| `src/toon.wesl`, `src/toon.rs` | Cel shading and ink outlines |
| `src/hud.rs` | Interface |
| `src/demo.rs` | Self-playing modes for testing |

## Checking changes

    cargo test
    cargo run -- --tour shots
    cargo run -- --demo shots --swarm 250

The tour skates a few set lines, and the demo fights by itself and logs the frame rate. Both
save screenshots to `shots` and exit within 20 seconds.

GitHub builds and tests every push on macOS and Windows. Each build's game can be downloaded
from its page under Actions for a week.
