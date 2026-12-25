# T-8 answers

Source: factory answer inbox, t-8.answers/001.md (question q-0067).

## Answer 1: eunho at 2026-12-25T23:21:51Z


One more build round. Fix r1 and r3 as review.md describes. For r2, do not support jump hosts: before connecting, ask `ssh -G` for the destination's settings, and refuse one that uses ProxyJump with a clear message. Do not try to control the jump's settings. Record a custom ProxyCommand as a known limit in DESIGN.md. This also covers the verify and review that follow.
