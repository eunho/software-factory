---
skill: agent-browser
factory-relationship: bundled
---

# agent-browser in the factory

`agent-browser` lets a seat drive a real browser: open pages, inspect snapshots,
fill forms, take screenshots, and verify web behavior.

- Upstream: Vercel agent-browser CLI (https://github.com/vercel/agent-browser).
- `LOCAL-INSIGHTS.md` records command compatibility notes and gotchas.
- The upstream `SKILL.md` is kept close to its source; factory notes live in
  this companion file.

## Use in a ticket

- The verify seat may use this skill to prove UI criteria on the real app.
- The build seat may use it to reproduce a UI defect.
- Save evidence under `docs/sdlc/<ticket-id>/evidence/`.
- Close the browser when done (`agent-browser close`).
- Never record credentials, cookies, or tokens in evidence.
