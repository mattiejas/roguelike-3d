# Roguelike 3D

A goofy, cel-shaded 3D roguelike to play with friends, in early development. Built with
[Bevy](https://bevy.org) 0.20 in Rust. What it should become is in the
[design](docs/design.md), and its vocabulary in the [glossary](GLOSSARY.md).

Right now it is a skating playground:

    cargo run

| While playing | |
|---|---|
| WASD | Skate |
| Space | Jump. Hold it next to a wall to ride, let go to leap off |
| Mouse, left click | Aim, shoot |
| E | Switch on the Teleporter when near it, and leave with it once it is charged |
| T | Start or stop the Slimes |
| Esc | Pause. Switching to another window does too |

| In a menu | |
|---|---|
| Up and down, W and S, or the mouse | Select |
| Enter, Space or left click | Confirm |
| Left and right, A and D, or drag | Change a setting |
| Esc | Back, or resume |
| R | Skate again after dying |

| Setting | |
|---|---|
| Mouse sensitivity | 0.2 to 2.0 |
| Invert vertical look | Off or on |
| Field of view | 50° to 80°, standing still. Speed widens it |
| Speed lines | The lines and paper frame when going fast, off or on |
| HUD size | 80% to 130% |
| Fullscreen | Off or on |
| Volume | 0% to 100% |
| Sound | Off or on. Off keeps the volume for later |

Settings are kept in `Roguelike 3D/settings.txt`, in `~/Library/Application Support` on macOS
and `%APPDATA%` on Windows.

## Where things are

| File | What it does |
|---|---|
| `src/skate.rs` | How the Skater moves. The numbers that decide the feel are at the top |
| `src/playground.rs` | Ramps, quarter-pipes and walls |
| `src/ground.rs` | Collision queries shared by everything that moves |
| `src/player.rs` | The players: input, movement, camera |
| `src/skater.rs` | What the Skater looks like |
| `src/enemy.rs` | Slimes, spawning, difficulty over time |
| `src/stage.rs` | Moving everyone to the next Stage, and what is cleared then |
| `src/teleporter.rs` | The Teleporter: where it stands, its Zone and its charge |
| `src/combat.rs` | Shots, damage, on-hit and on-kill effects |
| `src/items.rs` | Items and how they stack |
| `src/toon.wesl`, `src/toon.rs` | Cel shading and ink outlines |
| `src/flow.rs` | Which screen is up, starting and pausing a Run |
| `src/hud.rs`, `src/hud/` | What you see while playing: health, speed, Items, Run time, warnings, the Teleporter |
| `src/hud/rush.wesl` | The paper frame and speed lines when going fast |
| `src/menu.rs`, `src/menu/` | Title, pause, settings and death. How pages come and go, and how you choose |
| `src/sound.rs`, `src/sound/` | What is heard, from where, and how many at once |
| `art/sounds/make.py` | Makes every sound. Sources and licences are [listed](assets/sounds/README.md) |
| `src/theme.rs` | Colours, fonts, images and placement for the HUD and menus |
| `src/panel.wesl`, `src/panel.rs` | Inked comic panels, bursts and meters |
| `src/parts.rs` | Item cards and keycaps, which the HUD and menus share |
| `src/settings.rs` | What can be set, and the file that remembers it |
| `src/demo.rs`, `src/ui_tour.rs` | Self-running modes for testing |

## Checking changes

    cargo test
    cargo run -- --tour shots

| Option | |
|---|---|
| `--tour <folder>` | Skates a few set lines |
| `--demo <folder>` | Fights by itself, dies, restarts, and logs the frame rate |
| `--swarm <number>` | Starts the demo with that many Slimes |
| `--idle <number>` | Adds that many idle Skaters, in a normal Run too |
| `--ui <folder>` | Goes through every screen and HUD situation |

Tour, demo and `--ui` save screenshots to the folder, ignore your settings, and exit by
themselves within half a minute. They play sound at the default volume, and log how loud it got:
above 1, it was limited to fit.

GitHub builds and tests `main` on macOS and Windows after each merge. Pull requests don't start a
build; run one for a branch with `gh workflow run build.yml --ref <branch>`. Each build's
game can be downloaded from its page under Actions for a week.
