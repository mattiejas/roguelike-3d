# Each player's computer controls its own Character

In co-op, one player's computer (the Host) runs the Run: enemies, Items, Money and Stage generation. Each player's own computer decides where their Character is, and the Host trusts it. The usual approach is for the Host to check or decide all movement, but skating and wallriding have to feel instant even on a slow connection, and predicting and correcting fast movement is a lot of work for a small project.

## Consequences

- Players can cheat with their own movement. That is accepted because the game is played among friends. Public matchmaking would mean revisiting this decision.
- There are no servers to run, but the Run ends if the Host leaves.
