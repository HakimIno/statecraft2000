# Game AI

Own decision rules and decision memory for autonomous actors: the developers
and the [AI governors](../systems/ai.md). Use [authorized views](../contracts/EVENTS.md) and submit ordinary
[requests](../contracts/COMMANDS.md). Keep simulation-relevant memory in saves.

Filter by preconditions and available resources. Score feasible options by
expected benefit, costs and risk, including waiting. Use stable tie breaks,
cooldowns and a switching margin to prevent oscillation. Test abstention,
rejection and recovery after a constraint changes.

Keep strategic goals, operational allocation and tactical orders separate.
Use bounded utility evaluation for routine decisions. No runtime LLM dependency.
