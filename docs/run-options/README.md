# Run options in Edit Configurations — the user's path, step by step

The form is the plugin's real page and every answer (arguments read into fields, fields made
into arguments) comes from the plugin's real code through `examples/bridge.rs`. It is shown in a
plain browser window of about the size it has in the dialog — **not inside OpenIDEA**; the IDE's
dialog is played by the test (it keeps the configuration the form patches). The same form in
OpenIDEA's own dialog: `docs/desktop-ide/`.

Regenerate: `cargo build --example bridge && node tools/visual/options.js`.

| # | The user… | …and sees |
|---|---|---|
| [1-first-open](1-first-open.png) | Opens Run › Edit Configurations… and selects “Gauge: Specifications”. | The command the configuration executes, and the three options most runs need: environments, tags, parallel. The rest is folded under “More options”. Nothing is changed by opening it. |
| [2-rows-and-tags](2-rows-and-tags.png) | Opens “More options”, types rows 1-3, and tags !slow. | The command line follows; the configuration the IDE keeps has the same arguments (it saves them on OK/Apply). |
| [3-smoke-staging-parallel](3-smoke-staging-parallel.png) | Clicks staging then ci, the tag chip smoke, Run in parallel, 4 streams, eager, 2 runs for scenarios tagged email. | Environments are numbered in the order they apply; the parallel fields light up; one command line sums it up. |
| [4-mistakes-explained](4-mistakes-explained.png) | Types rows “1..3” and group 9 of 4 streams. | Each field says what is wrong; the wrong values are not put on the command line, and the dialog cannot be confirmed with them. |
| [5-random-order-more-arguments](5-random-order-more-arguments.png) | Order random with seed 42, and something the form has no field for. | The seed field appears only for random order; what is typed in “More arguments” goes on the command line as typed. |
| [6-another-configuration](6-another-configuration.png) | Selects “Gauge: Specifications in Parallel” in the list. | The form reads that configuration: parallel on, 2 streams, environment ci; a flag it has no field for stays in “More arguments”. |
| [7-failed-has-no-options](7-failed-has-no-options.png) | Selects “Gauge: Failed Scenarios”. | No fields: Gauge takes no other option with --failed, and the form says so. |
| [8-narrow-dark](8-narrow-dark.png) | A narrow dialog (620 px), dark scheme. | One option per line still; “More options” opens by itself only when the configuration uses one of them (here it does not). |

## Checks: 13/13

- ✓ Opens on the configuration's arguments — `gauge run --simple-console --verbose --hide-suggestion`
- ✓ Short: three options and “More options”, in under 240 px — `{"fields":["environments","tags","parallel"],"tall":227,"asked":0}`
- ✓ Typing keeps the focus and updates the command — `gauge run --simple-console --verbose --hide-suggestion --tags '!slow' --table-rows 1-3`
- ✓ The IDE's configuration gets the arguments — `run --simple-console --verbose --hide-suggestion --tags !slow --table-rows 1-3`
- ✓ Environments in click order, parallel, retries — `gauge run --simple-console --verbose --hide-suggestion --env staging,ci --tags smoke --parallel -n 4 --strategy=eager --max-retries-count 2 --retry-only email`
- ✓ …and the configuration has them — `run --simple-console --verbose --hide-suggestion --env staging,ci --tags smoke --parallel -n 4 --strategy=eager --max-retries-count 2 --retry-only email`
- ✓ Mistakes are explained and left out of the command — `gauge run --simple-console --verbose --hide-suggestion --env staging,ci --tags smoke --parallel -n 4 --strategy=eager --max-retries-count 2 --retry-only email`
- ✓ The IDE is told what is wrong — `tableRows,group`
- ✓ Fixed: nothing blocks the dialog
- ✓ Random order shows the seed field; other arguments are kept as typed — `gauge run --simple-console --verbose --hide-suggestion --env staging,ci --tags smoke --parallel -n 4 --strategy=eager --max-retries-count 2 --retry-only email --sort=random --random-seed 42 --fail-safe=false '--my flag'`
- ✓ Another configuration: its arguments become the fields — `{"on":true,"n":"2","more":"--color","env":true}`
- ✓ Rerun failed has nothing to choose, and says why
- ✓ No script errors
