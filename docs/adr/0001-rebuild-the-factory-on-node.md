# 0001: Rebuild the factory on Node

Status: accepted (approved by the operator on GH-2, 2026-11-18)
Date: 2026-11-18
Ticket: GH-2

## Context
The factory was a Python program limited to the standard library, with no third-party
dependencies, so that it installed nowhere and could be audited in one sitting. The
operator now wants it rebuilt on the pattern of the Tiny Software Factory (TSF): a browser
app with tickets in a list, a durable lead agent on the Claude Agent SDK, and one action
registry shared by the app and the agents. TSF is a Node app, and its registry, SDK
adapter, settings and client can be adapted rather than rewritten. The Python factory is
also POSIX-only (`fcntl`, process groups, launchd and systemd), and on the operator's
Windows machine 11 of its 16 test modules fail to import
(`docs/sdlc/gh-2/evidence/python-tests-windows.txt`).

## Decision
The factory becomes a Node 24+ app written as ES modules in plain JavaScript, with no build
step. Its runtime dependencies are the Claude Agent SDK, zod, croner and marked, each pinned
to an exact version, with the lock file committed. Adding any other dependency needs an
ADR. Tests use `node:test`, run offline, and spend nothing.

The Node version grows beside the Python one under its own entry point, sharing the
`$FACTORY_HOME` file formats, and takes over `bin/factory` in one change, after which the
Python package and its tests are deleted. Until then the Python implementation and its
tests are the behavior to match, and the gate runs the Node suite plus the Python suite
wherever Python can run it (macOS and Linux). On Windows the Python tests are the reference
the Node tests are ported from, not a check.

The Node factory runs on Windows, macOS and Linux. Where the platforms differ (killing a
timed-out agent's process tree, file locks, installing the service), each gets its own path;
the service is a logon task on Windows. Gate checks still run through bash, which is Git
Bash on Windows.

## Alternatives
- **Stay on Python and add the Agent SDK for Python and a browser app.** Keeps the
  language, but none of TSF's code carries over, the browser app is JavaScript anyway, and
  the Windows gaps remain to be fixed.
- **TypeScript.** Types would help, but it adds a build step, and TSF runs as plain
  JavaScript. JSDoc covers the type shapes that matter.
- **Route each command to Node as soon as it is ported.** Every child would be used for
  real from day one, but a daemon run would then mix two implementations on one set of
  files, which is harder to verify than one switch.

## Consequences
Installing the factory now needs Node and `npm install`, and dependencies need updates and
review. Windows support adds a second path wherever processes, locks or services are
platform-specific, and each needs a test. The server and the app share one language, and TSF's patterns apply directly. The
transition keeps two implementations in the tree until the takeover.
