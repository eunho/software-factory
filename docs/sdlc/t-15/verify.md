# T-15 verification

**Pass.** Verified the pushed candidate `be238cac0bb0a9cfe1cf4ae447f8075b3c0640e6`
in run `q-0151-r1`. The factory gate was green on that candidate. This run
changed only T-15 verification artifacts and status.

| Criterion | Verdict | Result and evidence |
| --- | --- | --- |
| AC1 | Pass | Settings for every project and for one project, Needs you, Machines, Add a repository, and New ticket all named the settings lock and displayed `factory open`. Settings mutation buttons were hidden. [Independent browser log](evidence/verify-browser.log) |
| AC2 | Pass | Disabled settings controls had different text and box styles at both scopes. All three configured repository checks showed the same disabled treatment. The retained browser probe also rendered a disabled textarea to exercise the shared style. [Independent browser log](evidence/verify-browser.log), [retained browser log](evidence/verify-page.log) |
| AC3 | Pass | The minimum measured contrast was 4.84:1 for disabled settings controls and configured repository checks, including effective opacity. [Independent browser log](evidence/verify-browser.log), [retained browser log](evidence/verify-page.log) |
| AC4 | Pass | Both lists offered the empty choice, the harness's known names in server order, the set name where applicable, and Other… last. All fixture entries could be selected. Native keyboard typeahead chose `haiku` from the project list. [Independent browser log](evidence/verify-browser.log), [retained browser log](evidence/verify-page.log) |
| AC5 | Pass | An unknown configured name was selected in each list and survived an effort change in the posted body. The project list kept `Opus` distinct from `opus`. [Retained browser log](evidence/verify-page.log), [independent browser log](evidence/verify-browser.log) |
| AC6 | Pass | Both controls opened an empty, separately named field for the role and model. Choosing a known entry removed that field. [Retained browser log](evidence/verify-page.log) |
| AC7 | Pass | One real pointer click saved each typed model and a typed At once value without a preliminary blur. A refresh during a held Save press preserved the click. Saved custom names appeared selected with the text field removed. [Retained browser log](evidence/verify-page.log), [independent browser log](evidence/verify-browser.log) |
| AC8 | Pass | Empty and whitespace-only names made zero POSTs. The message named the role and the missing models, and the draft remained selected. [Independent browser log](evidence/verify-browser.log), [retained browser log](evidence/verify-page.log) |
| AC9 | Pass | The harness switch cleared both choices, closed the custom field, and replaced the names with the new harness's list. Returning offered the original model without selecting it. [Retained browser log](evidence/verify-page.log), [independent browser log](evidence/verify-browser.log) |
| AC10 | Pass | A selected entry and Other… drafts with and without text survived an actual redraw. A focused name field kept its focus and cursor position. A periodic refresh preserved the focused native select node. [Retained browser log](evidence/verify-page.log), [independent browser log](evidence/verify-browser.log) |
| AC11 | Pass | An unnamed Other… draft marked its row and counted in Save. Reset, Leave out, and a successful Save cleared their covered drafts. A refused Save retained the draft and showed the server's message. [Retained browser log](evidence/verify-page.log), [independent browser log](evidence/verify-browser.log) |
| AC12 | Pass | At 1280 CSS px, each model select had 144 px. The widest measured value was `claude-opus-5-6` at 142 px. All nine Codex names returned by the model source fit. [Independent browser log](evidence/verify-browser.log), [model data](evidence/verify-contract.log) |
| AC13 | Pass | Captured exact save bodies at both scopes. Custom names were trimmed, an empty choice was encoded as `null`, and Other… never appeared in a posted model. The product diff touched only the embedded JS and CSS. [Retained browser log](evidence/verify-page.log), [independent browser log](evidence/verify-browser.log), [contract diff](evidence/verify-contract.log) |
| AC14 | Pass | The Agent settings section documents the lock, Other…, and preservation of a set name outside the known list. The API row describes known models per harness. [Contract diff](evidence/verify-contract.log) |
| AC15 | Pass | Format and Clippy succeeded. The locked suite passed 244 tests (126 unit, 12 CLI flow, 91 cycle, 15 machines). [Gate log](evidence/verify-gate.log) |

The browser runs also covered no known Codex models, a selected name removed
from a refreshed model list, a custom model named `other`, a typed name matching
a known name, an invalidated page key with an unsaved choice, a role without a
second try, and a team model filled using Set.

## Commands and coverage

- `node docs/sdlc/t-15/evidence/page.mjs` passed 42 checks in headless Chrome.
- `node docs/sdlc/t-15/evidence/verify-browser.mjs` passed the independent
  checks. It served the candidate files over localhost with an isolated
  stand-in for the hub and recorded the actual browser POST bodies.
- `factory api /api/agents | jq -c .models` supplied the model list for the
  independent fixture. The contract log also records the exact candidate diff
  and browser version.
- `cargo fmt --check && cargo clippy --all-targets --locked -- -D warnings`
  and `cargo test --locked` both exited 0.

Browser coverage used headless Chrome with fixture responses. Live hub saves
and other browsers were outside this proof. Chrome opened the native picker
and retained the focused select through polling. The headless popup closed
after pointer release before the next poll, so the refresh check establishes
DOM continuity and focus retention.

## Findings

None. Route to Review.
