# Design

Agreed on 2026-12-25. Terms in capitals are defined in the [glossary](../GLOSSARY.md).

A goofy, good-looking, cel-shaded 3D roguelike for 1–4 friends online, inspired by Risk of Rain 2 and The Binding of Isaac. It should be small enough to finish, by one person and Claude in spare time. It runs on macOS and Windows, and nothing in the build may need CMake.

## A Run

Five Stages in 30–40 minutes, with a final Boss on the fifth. Difficulty rises with time throughout.

1. Explore a Stage and kill enemies. Every player earns the full Money for every kill, in their own wallet.
2. Buy Chests, scattered around the Stage. The Item drops on the ground and anyone can take it.
3. Find the Teleporter and switch it on. The Boss appears and the Teleporter starts charging. It charges in proportion to the living players inside the Zone, so 2 of 4 means half speed.
4. When it is charged and the Boss is dead, enemies stop appearing, but the difficulty clock keeps running. Players can loot for as long as they like.
5. Anyone can then activate the Teleporter. It takes everyone along, wherever they are.

Money carries over to the next Stage, where Chests cost more. A Boss drops one Item per player, always Rare.

## Movement and camera

Over-the-shoulder camera, with aim independent of the direction of travel. Every Character has their own way of moving, so every part of a Stage must be reachable by all of them, with faster lines for some.

## Characters

Everyone has the same four Ability slots: main fire, secondary, movement and special. The last three have cooldowns.

**Skater**: momentum-based. Builds up speed and carries it through turns and jumps. Stopping is possible but weak. Wallriding works as in Overwatch: hold jump next to a wall to stick to it and glide along without falling, and let go to leap off with extra speed. There is no time limit, but you have to keep moving. No music aura.

- Main fire: a rapid pistol.
- Secondary: a shotgun blast that knocks enemies back, and pushes you the other way in the air.
- Movement: a burst of speed in the direction you are heading.
- Special: for a few seconds, your speed adds to your damage.

The Skater needs their own look and personality, clearly distinct from Lúcio.

**Pogo**: bounces high and slams down. The Abilities are not designed yet; do that once the Skater feels good.

## Items

Items Stack without limit. An Item's effect can set off *other* Items, but never itself again in the same chain. For Items that trigger by chance, each copy raises the chance as well as the strength. Above 100% there is a guaranteed trigger plus a chance of another.

| Item | Rarity | Effect | Each extra copy |
|---|---|---|---|
| Quick Trigger | Common | Faster attacks | Faster still |
| Chain Spark | Common | Hits may arc lightning | More chance, more enemies |
| Sticky Bomb | Common | Hits may attach a bomb | More chance, more damage |
| Vampire Teeth | Common | Hits heal you a little | Heals more |
| Soup Thermos | Common | Heals you when you haven't been hit recently | Heals faster |
| Hermes Boots | Common | Hold a direction to build up a sprint, kicking up dust | Higher top speed |
| Cloud in a Bottle | Common | An extra jump in a puff of cloud | One more jump |
| Volatile Heart | Rare | Killed enemies explode | Bigger explosion |
| Angel Wings | Rare | Hold jump to fly briefly, then glide | Longer flight |

Chests give mostly common Items. Terraria is an inspiration for the ideas; the artwork is our own.

## Enemies

Slime, Raven, a heavy charger, and a giant slime Boss that splits when hurt. The final Boss comes later.

## Co-op

- Invite only, up to four players, macOS and Windows together. Solo play works the same way, as a group of one.
- One player is the Host. See [ADR 1](adr/0001-players-control-their-own-character.md).
- The Host forwards a port and friends connect to the Host's address. No Steam for now. A join password, because the port is open to the internet.
- A Downed player is revived by a friend staying close for a few seconds. Otherwise they return at the next Stage. The Run is lost when everyone is Downed. Playing solo, reaching zero health ends the Run.
- Friends can join or rejoin when a Stage starts. Someone rejoining keeps their Items. A newcomer gets as many random Items as the player who has the fewest.
- Bigger groups get more enemies, more Chests and tougher Bosses.
- Libraries: `bevy_replicon` with `bevy_replicon_renet`. `lightyear` was ruled out because it pulls in CMake by default.

## Look

A sunny rooftop city with halfpipes, billboards and long walls. All Stages share it at first, each with its own time of day and colours. Stages are assembled from handmade Pieces in a new arrangement each time.

Simple shapes until skating is fun, then models and animation made with Blender scripts, starting with the Skater. Free models only for background props.

## Controls

Keyboard and mouse first. Controllers before a release.

## Build order

1. Git, and automatic macOS and Windows builds.
2. A playground with ramps and walls. Get skating and wallriding right.
3. Two players skating in it together, one of them on Windows. If this isn't fun, fix it before going further.
4. Make the Skater and playground look great.
5. Generated Stages, then Money, Chests, the Teleporter and the Boss.
6. Pogo, the other enemies and Items, and the final Boss.

## Not in the first version

A shop, unlocks or anything else that carries over between Runs, corrupted Items, endless mode, split-screen, public matchmaking, shareable seeds.
