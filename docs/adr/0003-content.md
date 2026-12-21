# 0003 • Author gameplay definitions in TOML

Accepted. Scenario loading implemented in [Task 003](0005-hybrid-grid.md).

Designers need reviewable scenario and balance data with stable references.
Choose TOML for its readable tables and familiarity to Rust contributors. RON
would express Rust enums more directly but couple the examples to Rust syntax.

Validate and resolve references once at load time. Keep runtime state separate
from definitions. Complex nested tables may need splitting as content grows.
The [data contract](../contracts/DATA_SCHEMA.md) defines compatibility checks.
This decision selects neither a parser library nor a save or wire encoding.
