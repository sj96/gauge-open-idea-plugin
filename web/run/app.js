// The form of a Gauge run configuration in Run › Edit Configurations…: the arguments of
// `gauge run` as fields. The IDE keeps the configuration; this page reads its arguments
// (`openidea.runConfig.get`), shows them as options, and writes back the arguments the
// options make (`openidea.runConfig.patch`). The plugin's code turns arguments into options
// and back (src/run.rs), and says what the project offers: environments, tags.
(() => {
  "use strict";

  const api = window.openidea;
  const root = document.getElementById("root");

  const state = {
    config: null, // the run configuration as the IDE has it
    model: null, // what the plugin made of its arguments
    message: "",
    saved: true,
    copied: false,
    more: null, // the options few runs need are shown; null: decided when the configuration opens
  };

  const h = (tag, props, ...children) => {
    const el = document.createElement(tag);
    for (const [key, value] of Object.entries(props ?? {})) {
      if (value == null || value === false) continue;
      if (key === "class") el.className = value;
      else if (key === "dataset") Object.assign(el.dataset, value);
      else if (key.startsWith("on")) el.addEventListener(key.slice(2), value);
      else if (key in el) el[key] = value;
      else el.setAttribute(key, value);
    }
    for (const child of children.flat(Infinity)) {
      if (child == null || child === false) continue;
      el.append(child.nodeType ? child : document.createTextNode(String(child)));
    }
    return el;
  };

  const send = (message) => api?.postMessage(JSON.stringify(message));

  // ---------------------------------------------------------------- loading and saving

  const session = Math.floor(Math.random() * 1e9);
  let request = 0;
  let saveTimer = 0;
  let retries = 0;
  let edits = 0; // what the user changed so far
  let sent = 0; // the changes the plugin was told of

  const same = (a, b) => JSON.stringify(a ?? []) === JSON.stringify(b ?? []);
  const about = () => ({ args: state.config?.args ?? [], cwd: state.config?.cwd ?? "" });
  let saving = ""; // the request whose answer goes to the IDE

  const load = () => {
    request += 1;
    send({ op: "load", id: `${session}:${request}`, ...about() });
  };
  const saveNow = () => {
    clearTimeout(saveTimer);
    request += 1;
    sent = edits;
    saving = `${session}:${request}`;
    send({ op: "save", id: saving, ...about(), options: state.model.options });
  };
  /** The configuration of the IDE gets the arguments the options make. */
  const give = async (args) => {
    if (same(args, state.config?.args)) return;
    try {
      state.config = (await api.runConfig.patch({ args })) ?? { ...state.config, args };
    } catch (error) {
      state.message = String(error?.message ?? error);
    }
  };
  /** The IDE changed the configuration (another one chosen, its arguments typed): read again. */
  const follow = (config) => {
    if (!config) return;
    const other = config.id !== state.config?.id || !same(config.args, state.config?.args) || config.cwd !== state.config?.cwd;
    state.config = config;
    if (!other) return;
    edits = sent = 0;
    state.saved = true;
    state.model = null;
    state.more = null;
    load();
  };
  /** Keeps what was typed once the user pauses; the command line follows. */
  const save = (delay = 250) => {
    edits += 1;
    state.saved = false;
    clearTimeout(saveTimer);
    saveTimer = setTimeout(saveNow, delay);
    status();
  };

  const receive = (text) => {
    let message;
    try {
      message = JSON.parse(text);
    } catch {
      return;
    }
    if (message.op === "changed") {
      // Tags and environments of the project may have changed; not while typing.
      if (state.saved) load();
      return;
    }
    if (message.op !== "data" || message.id !== `${session}:${request}`) return;
    if (message.id === saving && !message.error) give(message.args);
    // The project is still being read: its tags come with a later answer.
    if (message.reading && retries < 40) {
      retries += 1;
      setTimeout(() => state.saved && load(), 500);
    }
    const first = !state.model || !!message.error !== !!state.model.error;
    const before = state.model?.options;
    // Typed since this was asked: what the user typed stays, and is saved by its own timer.
    const pending = sent !== edits && !!before && !message.error;
    // The fields stay as the user left them (a value Gauge would refuse is shown with what
    // is wrong with it, not removed); read from arguments only when a configuration opens.
    if (pending || (message.id === saving && before && !message.error)) message.options = before;
    state.model = message;
    state.saved = !pending;
    // While the user types only the command line and the notes change: the fields keep
    // the focus and what is in them.
    if (first || !before || shape(before) !== shape(message.options)) render();
    else {
      const typing = document.activeElement?.dataset?.field;
      // What the plugin tidied (a trimmed name) is shown once the field is left.
      if (!typing) render();
      else refresh();
    }
  };
  /** What decides which controls exist: the switches of the options. */
  const shape = (p) => JSON.stringify([p.parallel, p.sort, p.environments, p.retries > 1 || !!p.retryOnlyTags, advancedSet(p) > 0, state.model?.tags?.length ?? 0, state.model?.shape]);

  const profile = () => state.model.options;

  // ---------------------------------------------------------------- what the user does

  const setOption = (key, value, redraw) => {
    profile()[key] = value;
    save(redraw ? 0 : 250);
    if (redraw) render();
  };

  const toggleEnvironment = (name) => {
    const p = profile();
    const at = p.environments.indexOf(name);
    if (at >= 0) p.environments.splice(at, 1);
    else p.environments.push(name);
    save(0);
    render();
  };

  /** Adds a tag to an expression: `smoke` → `smoke & payment`. */
  const addTag = (key, tag) => {
    const p = profile();
    const now = (p[key] ?? "").trim();
    if (now.split(/[\s&|!(),]+/).includes(tag)) return;
    p[key] = now ? `${now} & ${tag}` : tag;
    save(0);
    render();
    root.querySelector(`[data-field="${key}"]`)?.focus();
  };

  const copy = async () => {
    try {
      await navigator.clipboard.writeText(state.model.command);
      state.copied = true;
      refresh();
      setTimeout(() => ((state.copied = false), refresh()), 1500);
    } catch {
      // No clipboard here: the text can still be selected.
    }
  };

  // ---------------------------------------------------------------- what is wrong

  /** What Gauge would refuse or ignore, said before the run. */
  const notes = (p) => {
    const out = [];
    if (p.tableRows && !/^\d+(-\d+)?(,\d+(-\d+)?)*$/.test(p.tableRows.replace(/\s/g, "")))
      out.push(["tableRows", "Table rows are numbers or ranges: 1-3 or 1,4. Not used as written."]);
    if (p.randomSeed && !/^-?\d+$/.test(p.randomSeed.trim())) out.push(["randomSeed", "The seed is a whole number. Not used as written."]);
    if (p.parallel && p.group > 0 && !(p.streams > 0)) out.push(["group", "A group needs the number of streams (-n)."]);
    if (p.parallel && p.group > p.streams && p.streams > 0) out.push(["group", "The group is one of the streams: 1 to " + p.streams + "."]);
    if (p.parallelOnlyTags && p.parallel)
      out.push(["parallelOnlyTags", "--only needs allow_filtered_parallel_execution = true in the environment."]);
    if (p.retryOnlyTags && !(p.retries > 1)) out.push(["retryOnlyTags", "Used only when a scenario runs more than once."]);
    if (/(^|\s)(--failed|-f|--repeat)(\s|$)/.test(p.arguments ?? ""))
      out.push(["arguments", "--failed and --repeat cannot be combined with other options: use Rerun Failed instead."]);
    if (/(^|\s)(--machine-readable|-m)(\s|$)/.test(p.arguments ?? ""))
      out.push(["arguments", "--machine-readable prints JSON in place of the log: the test tree would stay empty."]);
    return out;
  };

  // ---------------------------------------------------------------- drawing

  /** One line of the form: the name and the flag on the left, the control on the right. */
  const field = (key, label, flag, control, hint) => {
    const note = notes(profile()).find(([k]) => k === key);
    return h(
      "label",
      { class: `field${note ? " bad" : ""}`, dataset: { key }, title: hint },
      h("span", { class: "label" }, label, flag ? h("code", { class: "flag" }, flag) : null),
      h("span", { class: "control" }, control),
      note ? h("span", { class: "note" }, note[1]) : null,
    );
  };

  const text = (key, placeholder, props) =>
    h("input", {
      type: "text",
      spellcheck: false,
      value: profile()[key] ?? "",
      placeholder,
      dataset: { field: key },
      oninput: (e) => setOption(key, e.target.value),
      ...props,
    });

  const number = (key, placeholder, props) =>
    h("input", {
      type: "number",
      min: 0,
      class: "num",
      value: profile()[key] > 0 ? profile()[key] : "",
      placeholder,
      dataset: { field: key },
      oninput: (e) => setOption(key, Math.max(0, Math.floor(Number(e.target.value) || 0))),
      ...props,
    });

  const check = (key, label, flag, title, redraw) =>
    h(
      "label",
      { class: "check", title },
      h("input", { type: "checkbox", checked: !!profile()[key], dataset: { field: key }, onchange: (e) => setOption(key, e.target.checked, redraw) }),
      h("span", null, label),
    );

  const seg = (key, choices, redraw) =>
    h(
      "span",
      { class: "seg" },
      choices.map(([value, label, title]) =>
        h(
          "button",
          { type: "button", class: (profile()[key] ?? "") === value ? "on" : null, title, dataset: { field: key, value }, onclick: () => setOption(key, value, true) },
          label,
        ),
      ),
    );

  const tagChips = (key) => {
    const tags = state.model.tags ?? [];
    if (!tags.length) return null;
    return h(
      "span",
      { class: "chips small" },
      tags.slice(0, 14).map((tag) => h("button", { type: "button", class: "chip", title: `Add ${tag}`, onclick: () => addTag(key, tag) }, tag)),
      tags.length > 14 ? h("span", { class: "hint" }, `+${tags.length - 14}`) : null,
    );
  };

  /** The options few runs need: how many of them are set is said while they are folded. */
  const ADVANCED = ["tableRows", "scenarios", "strategy", "group", "parallelOnlyTags", "retries", "retryOnlyTags", "failSafe", "sort", "randomSeed", "logLevel", "installPlugins", "arguments"];
  const isSet = (p, key) => (key === "retries" ? p.retries > 1 : typeof p[key] === "number" ? p[key] > 0 : !!String(p[key] ?? "").trim() && p[key] !== false);
  const advancedSet = (p) => ADVANCED.filter((key) => isSet(p, key)).length;

  const form = () => {
    const p = profile();
    const model = state.model;
    const environments = [...new Set([...(model.environments ?? []), ...p.environments])];
    const set = advancedSet(p);
    // Folded until asked for; a configuration that uses one of them opens with them shown.
    if (state.more == null) state.more = set > 0;
    return h(
      "div",
      { class: "groups" },
      field(
        "environments",
        "Environments",
        "--env",
        environments.length
          ? h(
              "span",
              { class: "chips" },
              environments.map((name) => {
                const at = p.environments.indexOf(name);
                return h(
                  "button",
                  {
                    type: "button",
                    class: `chip${at >= 0 ? " on" : ""}`,
                    dataset: { env: name },
                    title: at >= 0 ? "In use. Where two define a property, the first wins." : "Use this environment",
                    onclick: () => toggleEnvironment(name),
                  },
                  at >= 0 && p.environments.length > 1 ? h("b", null, at + 1) : null,
                  name,
                );
              }),
            )
          : h("span", { class: "hint" }, "No env directory in this project."),
        "None chosen: Gauge uses env/default.",
      ),
      field("tags", "Tags", "--tags", [text("tags", "all · smoke & !slow"), tagChips("tags")], "A tag expression. Click a tag of the project to add it."),
      h(
        "div",
        { class: "field", dataset: { key: "parallel" } },
        h("span", { class: "label" }, "Parallel", h("code", { class: "flag" }, "--parallel -n")),
        h(
          "span",
          { class: "control inline" },
          h(
            "label",
            { class: "check", title: "Specifications are divided over several runner processes" },
            h("input", { type: "checkbox", checked: !!p.parallel, dataset: { field: "parallel" }, onchange: (e) => setOption("parallel", e.target.checked, true) }),
            h("span", null, "Run in parallel"),
          ),
          p.parallel ? [number("streams", "CPU cores", { title: "Streams (-n): how many runner processes" }), h("span", { class: "hint" }, "streams")] : null,
        ),
      ),
      h(
        "button",
        {
          type: "button",
          class: `more${state.more ? " open" : ""}`,
          dataset: { act: "more" },
          onclick: () => {
            state.more = !state.more;
            render();
          },
        },
        state.more ? "▾ " : "▸ ",
        "More options",
        set ? h("span", { class: "count" }, `${set} set`) : h("span", { class: "hint" }, "rows, scenarios, retries, order, log level…"),
      ),
      state.more
        ? h(
            "div",
            { class: "advanced" },
            field("tableRows", "Data table rows", "--table-rows", text("tableRows", "all · 1-3 · 1,4"), "The preview's ▶ Row button overrides this."),
            field(
              "scenarios",
              "Scenario names",
              "--scenario",
              h("textarea", {
                rows: 1,
                spellcheck: false,
                value: p.scenarios ?? "",
                placeholder: "all · one name per line",
                dataset: { field: "scenarios" },
                oninput: (e) => {
                  e.target.rows = Math.min(4, Math.max(1, e.target.value.split("\n").length));
                  setOption("scenarios", e.target.value);
                  grow();
                },
              }),
            ),
            p.parallel
              ? [
                  field(
                    "strategy",
                    "Parallel strategy",
                    "--strategy",
                    seg("strategy", [
                      ["", "lazy", "A stream takes the next specification when it is free"],
                      ["eager", "eager", "Specifications are divided before the run starts"],
                    ]),
                  ),
                  field("group", "Only group", "--group", number("group", "all"), "For a CI job that runs one share of -n."),
                  field("parallelOnlyTags", "Parallel only tags", "--only", text("parallelOnlyTags", "all")),
                ]
              : null,
            field("retries", "Runs of a failing scenario", "--max-retries-count", number("retries", "1"), "1: no retry."),
            field("retryOnlyTags", "Retry only tags", "--retry-only", text("retryOnlyTags", "all")),
            field(
              "sort",
              "Order",
              "--sort",
              seg("sort", [
                ["", "default", "Gauge's own order"],
                ["alpha", "alpha", "By file name"],
                ["random", "random", "Shuffled: finds scenarios that depend on each other"],
              ]),
            ),
            p.sort === "random" ? field("randomSeed", "Random seed", "--random-seed", text("randomSeed", "new order every run")) : null,
            field(
              "logLevel",
              "Log level",
              "--log-level",
              seg("logLevel", [
                ["debug", "debug"],
                ["", "info"],
                ["warning", "warning"],
                ["error", "error"],
                ["critical", "critical"],
              ]),
            ),
            h(
              "div",
              { class: "field" },
              h("span", { class: "label" }, "Also"),
              h(
                "span",
                { class: "control inline" },
                check("failSafe", "Exit code 0 on failures", "--fail-safe", "For pipelines that must go on"),
                check("installPlugins", "Install missing plugins", "--install-plugins", ""),
              ),
            ),
            field("arguments", "More arguments", "", text("arguments", "anything else gauge run takes")),
          )
        : null,
    );
  };

  const commandLine = () => {
    const model = state.model;
    const whole = model.shape !== "run";
    return h(
      "div",
      { class: "command" },
      h("span", { class: "prompt" }, "$"),
      h("code", { class: "line", title: "What this configuration executes. A run of a file or a scenario adds its path." }, model.command),
      whole ? null : h("span", { class: "target", title: "A run started from a file, a folder or a scenario adds its path here." }, "+ the file or scenario you run"),
      h("span", { class: "status", id: "status" }),
      h("button", { type: "button", class: "btn small", dataset: { act: "copy" }, onclick: copy }, state.copied ? "Copied" : "Copy"),
    );
  };

  /** A configuration whose command line has nothing to choose. */
  const fixed = () => {
    const text = {
      failed: "gauge run --failed runs the scenarios that failed in the last run again, with the options of that run. Gauge takes no other option with it.",
      repeat: "gauge run --repeat runs the last run again, with its options. Gauge takes no other option with it.",
      other: "This configuration is not a run of specifications: it has no run options.",
    }[state.model.shape];
    return h("div", { class: "fixed" }, text);
  };

  /** Where the results of this configuration go. */
  const scope = () => {
    const own = String(state.config?.id ?? "").startsWith("plugin:");
    const long = own
      ? "Used by every Gauge run of this kind: gutter ▶, Gauge tree, preview, mind map, Run commands."
      : "A configuration you added: it runs from the IDE's Run menu and shows the log in the console. The test tree is filled by the Gauge configurations of the project.";
    return h(
      "div",
      { class: "scope", title: long },
      `Project ${state.model.project} · runner ${state.model.runner || "?"}`,
      own ? " · used by every Gauge run of this kind" : " · your own configuration: log only, no test tree",
    );
  };

  const status = () => {
    const el = document.getElementById("status");
    if (el) el.textContent = state.saved ? "" : "…";
  };

  /** The dialog gives the form the room its fields need: one scroll bar (the dialog's), not two. */
  let tall = 0;
  const grow = () => {
    const content = root.querySelector(".scroll");
    if (!content || !api?.runConfig) return;
    const last = content.lastElementChild;
    if (!last) return;
    // To the end of the last thing shown (margins and gaps included), plus the padding below.
    const height = Math.ceil(last.getBoundingClientRect().bottom - content.getBoundingClientRect().top + content.scrollTop + 18);
    if (Math.abs(height - tall) < 4) return;
    tall = height;
    api.runConfig.setHeight(height).catch(() => {});
  };
  window.addEventListener("resize", () => grow());
  // Whatever changes the height of what is shown (a line that wraps, a note under a field).
  if (window.ResizeObserver) new ResizeObserver(() => grow()).observe(root);

  /** What stops a run is told to the IDE: it keeps OK and Run off until it is fixed. */
  const problems = () => {
    if (!state.model || state.model.error || !api?.runConfig) return;
    const wrong = state.model.shape === "run" ? notes(profile()).filter(([key]) => ["tableRows", "randomSeed", "group"].includes(key)) : [];
    api.runConfig.setErrors(Object.fromEntries(wrong)).catch(() => {});
  };

  /** The command line and the notes again, without touching the field being typed in. */
  const refresh = () => {
    problems();
    root.querySelector(".command")?.replaceWith(commandLine());
    status();
    const count = root.querySelector(".more .count");
    if (count) count.textContent = `${advancedSet(profile())} set`;
    // A longer command line wraps: the form asks the dialog for the room again.
    grow();
    const bad = new Map(notes(profile()));
    for (const el of root.querySelectorAll(".field[data-key]")) {
      const note = bad.get(el.dataset.key);
      el.classList.toggle("bad", !!note);
      const old = el.querySelector(".note");
      if (note && old) old.textContent = note;
      else if (note) el.append(h("span", { class: "note" }, note));
      else old?.remove();
    }
  };

  const render = () => {
    const model = state.model;
    if (!model) return root.replaceChildren(h("div", { class: "empty" }, state.message || "Loading…"));
    if (model.error) return root.replaceChildren(h("div", { class: "empty" }, model.error));
    const scroll = root.querySelector(".scroll")?.scrollTop ?? 0;
    // Drawn again while a field has the focus: the focus and the caret stay where they were.
    const active = document.activeElement;
    const focused = active?.dataset?.field && !active.dataset.value ? [active.dataset.field, active.selectionStart, active.selectionEnd] : null;
    root.replaceChildren(h("div", { class: "scroll" }, commandLine(), scope(), model.shape === "run" ? form() : fixed()));
    root.querySelector(".scroll").scrollTop = scroll;
    problems();
    grow();
    if (focused) {
      const again = root.querySelector(`[data-field="${focused[0]}"]`);
      again?.focus();
      try {
        if (focused[1] != null) again?.setSelectionRange(focused[1], focused[2]);
      } catch {
        // A number field has no selection to restore.
      }
    }
    status();
  };

  render();
  if (!api) {
    state.message = "This page is shown inside OpenIDEA.";
    render();
    return;
  }
  api.onMessage(receive);
  const start = async () => {
    // In Edit Configurations the IDE hands the page the configuration it edits.
    if (api.runConfig) {
      try {
        state.config = await api.runConfig.get();
        api.runConfig.onChange(follow);
      } catch (error) {
        state.message = String(error?.message ?? error);
      }
    }
    load();
    // The page may be ready before the plugin is: ask once more if nothing came.
    setTimeout(() => state.model || load(), 1500);
  };
  start();
})();
