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
| `renetcode/src/server.rs` 13-15, 581-587 | Drops a pending connection after 5 seconds of silence | The sender chose when a request expires, so one burst filled all 4096 places for good. Goes by the time up to which packets were read, so that a long frame of the Host doesn't count |
| `renetcode/src/server.rs` 474-479 | The answer to a challenge has to be from the client id that asked | One id could get in twice, and the second kept a connection place that nothing freed |
| `renet/src/packet.rs` 254-255, 288-289 | A slice beyond the last one is an error | Crash |
| `renet/src/channel/slice_constructor.rs` 25-33 | The same, and every slice has to agree on how many there are | Crash |
| `renet/src/channel/reliable.rs` 348, `unreliable.rs` 184 | Pass that number along | For the line above |
| `renet/src/channel/reliable.rs` 14-16, 292-294, 296, 313-315 | At most 16,384 messages wait for an earlier one | Empty messages didn't count towards the memory limit, so they piled up |
| `renet/src/remote_connection.rs` 649-653 | The limit of 64 acknowledged ranges holds everywhere | Packets sent backwards made the list grow without end |
| `renet_netcode/src/server.rs` 97-101 | On Windows, reads on after a packet that is too large or a reply that never arrived | Both are reported as errors, which left everyone else's packets for the next frame |

To see them as a diff:

    diff -r -U1 ~/.cargo/registry/src/*/renetcode-2.0.0 vendor/renetcode

The tests in `src/net/strangers.rs` fail without these changes. `rustfmt.toml` keeps `cargo fmt`
away from the copies, and `cargo clippy` only looks at the game.

## Dropping the copies

Once upstream has the fixes:

1. Delete this folder, the `[patch.crates-io]` section in `Cargo.toml`, and the two lines in
   `build.rs` that name `vendor`.
2. Move to the versions with the fixes: `cargo update -p renetcode -p renet -p renet_netcode`,
   or a newer `bevy_replicon_renet`.
3. Run `cargo test strangers`. A failure names what upstream doesn't have yet. The one about
   packets that are too large can only fail on Windows.
