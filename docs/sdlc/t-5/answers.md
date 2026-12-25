# T-5 answers

Source: ~/.factory/instances/software-factory/tickets/t-5.answers/001.md (factory answer inbox, question q-0041)

<!-- factory:question q-0041 -->
## Answer 1: eunho at 2026-12-25T15:00:15Z

<!-- factory:human-answer -->

Go with a fix at the source. Make the factory's home folder absolute once, when it is read, and have `up` record a team file's absolute path. Add one test for both. Don't handle records written earlier with a relative path; note that in DESIGN.md as a known limit, and narrow AC2 and AC13 to match. Leave everything else as it is.
