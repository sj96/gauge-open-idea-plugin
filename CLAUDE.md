# Working rules for this repository

Rules the owner set for work on this plugin. They apply to every change.

- **Every bug gets a test scenario.** A bug that happened (reported by a user, found in a
  run, found in review) is fixed together with a test that fails without the fix. Check
  that it does fail without the fix. Record the bug and its test in `docs/REGRESSIONS.md`.
- **Evidence in the real product.** Do not rely on unit tests alone: install the plugin in
  the OpenIDEA window, use the feature, look at the result (`node integration/desktop/run.js`,
  pictures in `docs/desktop-ide/`). Every feature has clear evidence.
- **UI comes from use.** Start from the user's scenario and what they actually do, then
  design; after building, judge the result again from the user's point of view.
- **UI is judged by the user's ease.** A screen is right when the user understands it at
  a glance, can do the thing with few and easy actions, and sees the steps clearly: what to
  do first, what happens next, where to go when something is off. Convenience of the user
  comes before convenience of the code.
- **Any project size.** Behaviour is checked for small and large projects, on both sides
  of the sizes where the plugin changes its ways (about 1,000 files, 2,000 and 3,000
  specifications, 10,000 files) and up to 100,000 specifications.
- **Test results in a file.** After changes, `node tools/test-report.js` writes
  `docs/TEST-REPORT.md` (run it alone; it takes about 35 minutes).
- Test commands have time limits; no run is left hanging.
- UI text is English; conversation with the owner is in Vietnamese.
