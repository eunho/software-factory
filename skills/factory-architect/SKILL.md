---
name: factory-architect
description: >-
  Design or change a factory team: pods, seats, runtimes, edges, guidance,
  skills, and culture. Use when authoring a custom factory spec or diagnosing
  why a launched seat behaves badly.
allowed-tools: Bash(factory:*)
---

# Factory Architect

A factory is a team of stable seats in a repository. Design the smallest team
that can deliver reviewed work, then grow only where a measured bottleneck
appears.

## Before you write YAML

Know:

- the repository and the outcome the team delivers;
- which runtimes are installed and logged in (`claude`, `codex`);
- how autonomous the team should be (the factory default is mostly autonomous);
- who answers a blocked question and how a person is reached.

Run `factory specs list`, `factory agents list`, and `factory doctor` first.

## Layout

```
my-factory/
  factory.yaml          # FactorySpec (required)
  CULTURE.md            # team norms (required for 3+ seats)
agents/
  my-role/
    agent.yaml          # AgentSpec
    guidance/role.md    # role guidance
    startup/context.md  # optional boot grounding
```

Built-in agents are referenced with `builtin:agents/<name>`. A custom agent uses
`local:../../agents/<name>` relative to the factory spec directory. Custom
factories live under `~/.factory/specs/factories/<name>/`.

## Design steps

1. **Pods are bounded concerns.** Common pods: control, intake, delivery,
   assurance. One pod is fine for a pair.
2. **Seats are roles, not people.** A seat address is
   `<pod>-<member>@<instance>`. Keep ids short and stable; other specs and
   queue items address them.
3. **Pick a runtime and model.** Build and review must use different model
   families. Verify is independent too. Do not hardcode a model unless the
   environment requires it; omit it to let the harness choose its current
   default.
4. **Edges say who hands work to whom.** `delegates_to` is the primary path;
   `can_observe` is read-only context; `collaborates_with` is peer work;
   `escalates_to` is a blocker path.
5. **Guidance is the product.** Every seat gets a `guidance/role.md` that says:
   what it owns, what it must not do, its queue/CLI commands, its done
   condition, and when to stop. The starter seat files are the model.
6. **Skills are capabilities.** A seat profile lists the skills it should reach
   for. Never put a whole skill body in guidance; name it.
7. **Culture is the team contract.** Decision rights, handoff protocol, human
   policy, evidence rule, and safety in one file.
8. **Start small.** Pair, then add one seat at a time. A seat is a persistent
   conversation; idle seats cost almost nothing.

## Autonomy defaults for a new team

- Permission bypass: on by default (`FACTORY_YOLO=0` turns it off; a locked
  seat policy still wins).
- Clean closeouts continue. Do not add a human approval gate unless the work
  truly needs one.
- Each seat has a bounded role. The lead coordinates and does not implement.
- Every phase writes `docs/sdlc/<id>/status.json` and hands off with the queue.

## Validate and launch

```bash
factory specs validate my-factory/factory.yaml
factory specs preview my-factory
factory up my-factory --cwd /path/to/repo --dry-run
factory up my-factory --cwd /path/to/repo
factory ps --nodes
```

Validation is not proof. Check `factory ps`, send a bounded test task, and read
the queue before trusting the team.

## Diagnosis

| Symptom | Likely cause | Fix |
| --- | --- | --- |
| Seat does not know its role | missing or thin `guidance/role.md` | write ownership, commands, done condition |
| Seat does not use skills | skill not in profile or guidance | add it to `uses.skills` and name it in guidance |
| Seat stalls at a prompt | wrong runtime flags or locked policy | check `factory doctor` and launch posture |
| Work sits unclaimed | handoff not delivered or queue item missing | inspect `factory queue list` and `factory ps` |
| Lead does the work itself | role guidance too broad | restate: coordinate, do not implement |
| Two seats edit one tree | missing worktree boundary | one worktree and one writer per ticket |
| Person is pinged for routine work | gate or culture not autonomous | remove gate, apply `factory-human` policy |
