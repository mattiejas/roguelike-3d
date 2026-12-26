# Changed copies of the network libraries

As published, these let anyone who could reach the Host's port crash the game or keep friends
out, without the password. `[patch.crates-io]` in `Cargo.toml` makes every crate use these
copies instead. They are the sources from crates.io, unchanged except for the lines below, plus
the licence texts, which the published crates leave out. All three are "MIT OR Apache-2.0", by
Lucas Poffo, from <https://github.com/lucaspoffo/renet>.

| Folder | Copy of |
|---|---|
| `renetcode` | renetcode 2.0.0: connections and encryption |
| `renet` | renet 2.0.1: messages on top of that |
| `renet_netcode` | renet_netcode 2.0.1: reads and writes the UDP socket |

## Every change

Each is marked `PATCHED` in the source. Line numbers are those of the copies.

| Lines | What | Why |
|---|---|---|
| `renetcode/src/packet.rs` 381-385 | A sequence longer than 8 bytes is an error | Crash, before anything is decrypted |
| `renetcode/src/packet.rs` 286-291 | A packet with less left than its 16-byte tag is an error | Crash, before anything is decrypted |
| `renetcode/src/replay_protection.rs` 25-27 | Adds to the sequence without overflowing | Crash in builds that check for overflow, such as `cargo run`, before anything is decrypted |
| `renetcode/src/server.rs` 13-16, 590-596 | Drops a pending connection after 15 seconds of silence | The sender chose when a request expires, so one burst filled all 4096 places for good. 15 seconds is as long as a joiner keeps trying, so one that stalls on its first frames still gets in. A long frame of the Host doesn't count |
| `renetcode/src/server.rs` 416-420 | A connection request doesn't count as a sign of life from someone who is connected | Requests aren't sealed, so anyone could send one in the name of a friend who was gone, and keep their place taken |
| `renetcode/src/server.rs` 483-488 | The answer to a challenge has to be from the client id that asked | One id could get in twice, and the second kept a connection place that nothing freed |
| `renetcode/src/server.rs` 287-288, 304-305, 388-390 | Refused packets are logged at debug level | A line for each packet of a flood froze the Host and filled the disk |
| `renet/src/channel/unreliable.rs` 154-155, 170-171 | The same for messages there is no room for | The same |
| `renet_netcode/src/server.rs` 149-150 | The same for answers that can't be sent | The same |
| `renet_netcode/src/server.rs` 14-16, 91-93 | One update reads at most 2048 packets | Packets that arrive faster than they are read kept the Host in one frame |
| `renet_netcode/src/server.rs` 102-106, `client.rs` 118-121 | On Windows, reads on after a packet that is too large or a reply that never arrived | Both are reported as errors, which left everyone else's packets for the next frame |
| `renet/src/packet.rs` 254-255, 288-289 | A slice beyond the last one is an error | Crash |
| `renet/src/channel/slice_constructor.rs` 25-33 | The same, and every slice has to agree on how many there are | Crash |
| `renet/src/channel/reliable.rs` 348-349, `unreliable.rs` 186-187 | Pass that number along | For the line above |
| `renet/src/channel/reliable.rs` 14-16, 292-294, 296, 313-315 | At most 16,384 messages wait for an earlier one | Empty messages didn't count towards the memory limit, so they piled up |
| `renet/src/remote_connection.rs` 649-653 | The limit of 64 acknowledged ranges holds everywhere | Packets sent backwards made the list grow without end |

To see them as a diff:

    diff -r -U1 ~/.cargo/registry/src/*/renetcode-2.0.0 vendor/renetcode

`cargo fmt` and `cargo clippy` only look at the game, not at the copies.

## What they don't stop

- The 15 seconds stop a burst, not someone who keeps sending. A few hundred small packets a
  second hold every pending place for as long as they come, and about 15 seconds longer.
- A forged request still counts as a sign of life for a connection that is only pending. All it
  keeps is one of the 4096 places.

## What the tests cover

Most of the tests in `src/net/strangers.rs` fail without these changes. The exceptions:

- `a_long_frame_of_the_host_...` and `a_friend_with_a_slow_start_...` guard the 15 seconds
  themselves, and `a_friend_gets_in_during_a_flood_...` the limit on reading.
- The two about packets that are too large can only fail on Windows.
- The checks on a slice's index in `packet.rs` and `slice_constructor.rs` cover each other, so a
  test only fails without both.
- Nothing tests a reply that never arrived (error 10052), or the debug level of answers that
  can't be sent and of small messages there is no room for.

## Dropping the copies

Once upstream has the fixes:

1. Delete this folder, the `[patch.crates-io]` section in `Cargo.toml`, the two lines in
   `build.rs` that name `vendor`, and the row about `vendor/` in the main README.
2. Run `cargo metadata --format-version 1 > /dev/null` once, so that `Cargo.lock` names crates.io
   for the three again. The next step fails without it.
3. Move to the versions with the fixes: `cargo update -p renetcode -p renet -p renet_netcode`,
   or a newer `bevy_replicon_renet`. Raise `renetcode` under `[dev-dependencies]` to the version
   that the game then uses.
4. Run `cargo test strangers`, without `--release`: the test with a sequence close to the largest
   can only fail in a build that checks for overflow. A failure names what upstream doesn't have
   yet. Look at the Windows build too.
