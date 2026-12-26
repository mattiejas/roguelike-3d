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

## Skating together

One player hosts and up to three others join, on macOS and Windows in any mix. There is no menu
for it yet, so it starts from the command line. A downloaded build takes the same options as
`cargo run --`.

    cargo run -- --host --password skates --name Ada
    cargo run -- --join 203.0.113.7 --password skates --name Bo

| Option | |
|---|---|
| `--host` | Run the Run for the others |
| `--join <address>` | Join the Host at this address, such as `203.0.113.7` or `203.0.113.7:4000` |
| `--password <word>` | What the Host asks for, and what a joiner answers. None by default |
| `--name <name>` | What to call you, up to 16 letters. Not shown yet |
| `--port <number>` | Another UDP port than 26464, for the Host and everyone who joins |
| `--lag <ms>` | Holds back everything this computer sends and receives, to try a slow connection |

**The Host has to forward UDP port 26464.** In the settings of your router, look for "port
forwarding" and send UDP port 26464 to the same port on the computer that hosts. Let the game
through when the firewall of macOS or Windows asks. Friends then join your public address, which
a search for "what is my IP" tells you. On the same home network none of this is needed: join
the address that the computer has there, or `127.0.0.1` for two copies on one computer. Only
IPv4 works.

Everyone needs the same build of the game: built from the same source, or downloaded from the
same page.

Host for friends, and close the port afterwards. The password travels as plain text, so don't
use one that matters elsewhere. A stranger who can reach the port and keeps reconnecting can
hold the connection places, so that a friend hears "The Run is full." Someone who keeps
sending requests can keep friends out for as long as it lasts, and they hear "Nobody is hosting a
Run there."

Whoever leaves takes only their own Skater along. When the Host leaves, the Run ends for
everyone. A menu doesn't stop a shared Run: your Skater rolls on without you. Slimes and Items
aren't shared yet, so a shared Run has neither.

## Where things are

| File | What it does |
|---|---|
| `src/skate.rs` | How the Skater moves. The numbers that decide the feel are at the top |
| `src/playground.rs` | Ramps, quarter-pipes and walls |
| `src/ground.rs` | Collision queries shared by everything that moves |
| `src/player.rs` | The players: input, movement, camera |
| `src/skater.rs` | What the Skater looks like |
| `src/enemy.rs` | Slimes, spawning, difficulty over time |
| `src/combat.rs` | Shots, damage, on-hit and on-kill effects |
| `src/items.rs` | Items and how they stack |
| `src/toon.wesl`, `src/toon.rs` | Cel shading and ink outlines |
| `src/flow.rs` | Which screen is up, starting and pausing a Run |
| `src/hud.rs`, `src/hud/` | What you see while playing: health, speed, Items, Run time, warnings |
| `src/hud/rush.wesl` | The paper frame and speed lines when going fast |
| `src/menu.rs`, `src/menu/` | Title, pause, settings and death. How pages come and go, and how you choose |
| `src/net.rs`, `src/net/` | Playing together: hosting, joining, and where everyone else's Skater is |
| `build.rs` | Fingerprints the source, so that only the same builds play together |
| `vendor/` | Changed copies of the network libraries. What and why is [listed](vendor/README.md) |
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

To see a shared Run without a second person, start these two together:

    cargo run -- --host --tour shots/host
    cargo run -- --join 127.0.0.1 --tour shots/joiner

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
