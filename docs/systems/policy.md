# Housing permit fee

The [policy module](../../crates/simulation/src/policy.rs) owns active and
pending rates and the next allowed change tick per nation. It reads
[scenario rules](../contracts/DATA_SCHEMA.md) and the session clock.

1. A governor submits `SetPermitFee` through the [command path](../contracts/COMMANDS.md).
   At execution reject an out-of-range or unchanged rate, a second pending
   change, an unexpired cooldown or a deadline that would overflow.
2. [Economy](../../crates/simulation/src/economy.rs) checks both sides of the
   transfer. On success the nation pays its administration account from the
   treasury once, in minor units. Insufficient funds or overflow rejects the
   entire change. Payment and scheduling facts follow the commit.
3. At the start of each tick, activate due rates in nation ID order and emit
   one activation fact. A change accepted at T applies at T + delay. Another
   change can execute at or after activation + cooldown. No second payment
   occurs on activation. Snapshots include the pending request and deadlines.

The sandbox reports cost, delay, cooldown and current rate. A lower fee is
intended to improve a developer's margin at the expense of potential public
revenue per project. This could favor developers over other budget priorities.
Approved projects pay the active fee. Political reactions remain future work.

[Integration tests](../../crates/simulation/tests/commands.rs) cover timing,
balance conservation, refusals, snapshot isolation and input order.
[Housing tests](../../crates/simulation/tests/housing.rs) verify prices at approval and locked terms.
