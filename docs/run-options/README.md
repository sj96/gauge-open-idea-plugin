# Run options — the user's path, step by step

The page is the plugin's real page and every answer (profiles kept, command line, runs started)
comes from the plugin's real code through `examples/bridge.rs`. It is shown in a plain browser
window of the size of a bottom tool window on a 1440×900 screen — **not inside OpenIDEA**.

Regenerate: `cargo build --example bridge && node tools/visual/options.js`.

| # | The user… | …and sees |
|---|---|---|
| [1-first-open](1-first-open.png) | Opens Gauge Run Options (Tools menu or the ⚙ button of the preview). | One profile “Default”, every option with its gauge flag, and the command it makes: plain `gauge run`. |
| [2-fast-local-profile](2-fast-local-profile.png) | ＋ → names it “Local, rows 1-3”, types rows 1-3, tags !slow, ticks “Report every step”. | The command line follows each keystroke; the new profile is the one in use (green dot). |
| [3-smoke-staging-parallel](3-smoke-staging-parallel.png) | ＋ “Smoke on staging”: clicks staging then ci, the tag chip smoke, Run in parallel, 4 streams, eager, 2 runs for scenarios tagged email. | Environments are numbered in the order they apply; the parallel fields light up; one command line sums it up. |
| [4-mistakes-explained](4-mistakes-explained.png) | Types rows “1..3” and group 9 of 4 streams. | Each field says what is wrong; the wrong values are not put on the command line. |
| [5-switch-back-random-order](5-switch-back-random-order.png) | Clicks “Local, rows 1-3”, then order random with seed 42. | The profile is as it was left; the seed field appears only for random order. |
| [6-delete-asks](6-delete-asks.png) | Clicks Delete. | The button asks once more, naming the profile; Keep cancels. |
| [7-narrow-dark](7-narrow-dark.png) | Docks the tool window at the side (760 px), dark scheme. | The groups stack in two columns; nothing is cut off. (A new plugin process: profiles are per project in the IDE's storage, empty here.) |
| [8-preview-names-profile](8-preview-names-profile.png) | Looks at the preview of a specification. | The ⚙ button names the profile its ▶ buttons use (hover shows the arguments); a click opens the run options. |

## Checks: 9/9

- ✓ First open: one profile, plain command — `gauge run`
- ✓ Typing keeps the focus and updates the command — `gauge run --tags '!slow' --table-rows 1-3 --verbose`
- ✓ Environments in click order, parallel, retries — `gauge run --env staging,ci --tags smoke --parallel -n 4 --strategy=eager --max-retries-count 2 --retry-only email`
- ✓ Run all uses the profile — `gauge run --env staging,ci --tags smoke --parallel -n 4 --strategy=eager --max-retries-count 2 --retry-only email`
- ✓ Mistakes are explained and left out of the command — `gauge run --env staging,ci --tags smoke --parallel -n 4 --strategy=eager --max-retries-count 2 --retry-only email`
- ✓ Switching profile is one click — `gauge run --tags '!slow' --table-rows 1-3 --verbose`
- ✓ Random order shows the seed field — `gauge run --tags '!slow' --table-rows 1-3 --sort=random --random-seed 42 --verbose`
- ✓ No script errors
- ✓ Preview without saved profiles names Default
