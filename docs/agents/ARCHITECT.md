# Architect

Own the [crate graph](../ARCHITECTURE.md), shared contracts, ADRs and system
routing. Coordinate save boundaries with simulation and QA.

For each new dependency, identify the consumer, direction, narrower alternatives
and test impact. Record the decision and consequences in a numbered ADR.
Check for cycles and transitive graphics or IO dependencies in the headless path.
Require one writer and a defined failure path before introducing a system.
