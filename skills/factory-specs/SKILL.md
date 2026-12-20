---
name: factory-specs
description: >-
  Reference for factory, agent, and workflow spec files, discovery, and
  validation. Use when authoring specs, reading them, or fixing a validation
  error.
allowed-tools: Bash(factory:*)
---

# Specs

Specs are declarative files. They are portable: no local absolute paths in a
shared spec, and every referenced file resolves relative to the spec.

## Discovery

- Built-in specs are embedded in the `factory` binary.
- User specs live under `~/.factory/specs/factories/<name>/factory.yaml` and
  `~/.factory/specs/agents/<name>/agent.yaml`.
- `factory up path/to/factory.yaml` accepts a direct path.

```bash
factory specs list [--json]
factory specs show sdlc-factory
factory specs preview sdlc-factory
factory specs validate path/to/factory.yaml
factory agents list [--json]
factory agents show build
factory agents validate path/to/agent.yaml
```

## FactorySpec (`factory.yaml`)

```yaml
version: "0.2"
name: my-factory
summary: What this team delivers
culture_file: CULTURE.md

pods:
  - id: delivery
    label: Delivery
    members:
      - id: build
        agent_ref: "builtin:agents/build"   # or local:../../agents/build
        runtime: claude-code                # or codex
        model: optional-model-id            # omit to use harness default
        profile: default
        cwd: "."
        policy: default                     # default | locked | full-bypass
        guidance: []                        # extra guidance files
    edges:
      - kind: delegates_to
        from: define
        to: build

edges:
  - kind: delegates_to
    from: control-lead
    to: delivery-build
```

- `pods[].id` and `members[].id` are lowercase with dashes.
- Addresses are `<pod>-<member>`; top-level edge endpoints must exist.
- `runtime` is `claude-code` or `codex` when a process is launched.
- `policy`: `default` follows YOLO (on by default); `locked` forces the
  non-bypass posture; `full-bypass` forces permission bypass.
- `edges[].kind`: `delegates_to`, `can_observe`, `collaborates_with`,
  `escalates_to`.

## AgentSpec (`agent.yaml`)

```yaml
name: build
version: "1.0"
description: What this role is for
defaults:
  runtime: claude-code
profiles:
  default:
    uses:
      skills: [factory-skills, factory-sdlc, factory-build]
      guidance: [role]
      runtime_resources: []
resources:
  guidance:
    - id: role
      path: guidance/role.md
startup:
  files:
    - path: guidance/role.md
      delivery_hint: send_text
      required: true
```

- `name` is required and unique.
- Every skill named in `uses.skills` must resolve to a bundled or installed
  skill.
- Guidance files must exist, be non-empty, and contain no secret values.
- `cwd` is resolved relative to the repository passed to `factory up --cwd`.

## Validation rules

`factory specs validate` checks:

- YAML parses and required fields exist;
- names are unique, lowercase, and safe;
- every pod member's `agent_ref` resolves;
- every edge endpoint exists and edge kinds are known;
- the build and verify/review seats use different runtimes when both exist;
- guidance referenced by members exists.

`factory agents validate` checks YAML, name, profile skills, and guidance files.

## Runtime realization

Validation proves shape, not that a team works. After `factory up`:

1. `factory ps --nodes` shows each seat with a live session.
2. Read a startup packet and confirm guidance and skills are present.
3. Send one bounded task and watch it move through the queue.
4. Confirm the phase leaf writes `status.json` and runs `factory advance`.
