# Roguelike 3D

A cel-shaded third-person roguelike prototype, inspired by Risk of Rain 2 and The Binding of
Isaac. Built with [Bevy](https://bevy.org) 0.20 in Rust.

    cargo run

WASD to move, Space to jump, mouse to aim, hold left click to shoot, Esc to free the mouse,
R to restart after dying.

## Where things are

| File | What it does |
|---|---|
| `src/toon.wesl`, `src/toon.rs` | Cel shading and ink outlines |
| `src/arena.rs` | The room, and box collision |
| `src/player.rs` | Input, movement, camera |
| `src/enemy.rs` | Slimes, spawning, difficulty over time |
| `src/combat.rs` | Shots, damage, on-hit and on-kill effects |
| `src/items.rs` | Items and how they stack |
| `src/hud.rs` | Interface |
| `src/demo.rs` | Self-playing mode for testing |

## Checking changes

    cargo test
    cargo run -- --demo shots
    cargo run -- --demo shots --swarm 250

The demo plays by itself for 20 seconds, writes screenshots to `shots`, and logs the frame rate.
