# 0006 • Session command history and nation snapshots

Accepted in Task 004. Extends [authoritative ticks](0002-authority.md).

Host submissions can arrive in different orders. Store admitted requests and
receipts by actor and sequence for the session lifetime. Index future work by
tick and sort each due batch by request ID. Rejecting every sequence below a
high-water mark would discard valid reordered inputs. The known trade-off is
history growth. Revisit quotas, checkpoints and retention before network exposure.

Treat the host as trusted. It binds the actor independently of the payload.
The simulation checks grants both at admission and execution. See
[command semantics](../contracts/COMMANDS.md).

Keep the small array of live nations separate from immutable definitions and
land. Share it with snapshots and copy on write only when a view still exists.
This preserves previous views while avoiding map copies for fiscal changes.
Revisit the array if nation data grows beyond small aggregate records.
