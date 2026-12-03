// The options of `gauge run`, kept as named profiles. The profile shown is the one in use:
// every run started from the IDE (gutter, tree, preview, mind map, commands) gets its
// arguments. The plugin's code keeps the profiles and builds the command (src/run.rs); this
// page edits them.
(() => {
  "use strict";

  const api = window.openidea;
  const root = document.getElementById("root");

  const state = {
    model: null,
    message: "",
    saved: true,
    confirmDelete: false,
    copied: false,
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

  const load = () => {
    request += 1;
    send({ op: "load", id: `${session}:${request}` });
  };
  const saveNow = () => {
    clearTimeout(saveTimer);
    request += 1;
    sent = edits;
    send({ op: "save", id: `${session}:${request}`, options: state.model.options });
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
    // The project is still being read: its tags come with a later answer.
    if (message.reading && retries < 40) {
      retries += 1;
      setTimeout(() => state.saved && load(), 500);
    }
    const first = !state.model || !!message.error !== !!state.model.error;
    const before = state.model?.options;
    // Typed since this was asked: what the user typed stays, and is saved by its own timer.
    const pending = sent !== edits && !!before && !message.error;
    if (pending) message.options = before;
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
  /** What decides which controls exist: the profiles and the switches of the active one. */
  const shape = (options) => {
    const p = options.profiles.find((x) => x.id === options.active) ?? {};
    return JSON.stringify([options.active, options.profiles.map((x) => [x.id, x.name]), p.parallel, p.sort, p.environments, p.retries > 1, state.model?.tags?.length ?? 0]);
  };

  const profile = () => {
    const options = state.model.options;
    return options.profiles.find((p) => p.id === options.active) ?? options.profiles[0];
  };

  // ---------------------------------------------------------------- what the user does

  const set = (key, value, redraw) => {
    profile()[key] = value;
    save(redraw ? 0 : 250);
    if (redraw) render();
  };

  const choose = (id) => {
    state.model.options.active = id;
    state.confirmDelete = false;
    edits += 1;
    render();
    saveNow();
  };

  const fresh = (from) => {
    const options = state.model.options;
    const id = `p${Date.now().toString(36)}`;
    const names = new Set(options.profiles.map((p) => p.name));
    let name = from ? `${from.name} copy` : "New profile";
    for (let n = 2; names.has(name); n += 1) name = `${from ? `${from.name} copy` : "New profile"} ${n}`;
    options.profiles.push(from ? { ...from, environments: [...from.environments], id, name } : { id, name, environments: [] });
    options.active = id;
    edits += 1;
    render();
    saveNow();
    const input = root.querySelector('[data-field="name"]');
    input?.focus();
    input?.select();
  };

  const remove = () => {
    const options = state.model.options;
    if (options.profiles.length < 2) return;
    if (!state.confirmDelete) {
      state.confirmDelete = true;
      return render();
    }
    const at = options.profiles.findIndex((p) => p.id === options.active);
    options.profiles.splice(at, 1);
    options.active = options.profiles[Math.max(0, at - 1)].id;
    state.confirmDelete = false;
    edits += 1;
    render();
    saveNow();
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
    return out;
  };

  // ---------------------------------------------------------------- drawing

  const field = (key, label, flag, control, hint) => {
    const note = notes(profile()).find(([k]) => k === key);
    return h(
      "label",
      { class: `field${note ? " bad" : ""}`, dataset: { key } },
      h("span", { class: "label" }, label, flag ? h("code", { class: "flag" }, flag) : null),
      control,
      note ? h("span", { class: "note" }, note[1]) : hint ? h("span", { class: "hint" }, hint) : null,
    );
  };

  const text = (key, placeholder, props) =>
    h("input", {
      type: "text",
      spellcheck: false,
      value: profile()[key] ?? "",
      placeholder,
      dataset: { field: key },
      oninput: (e) => set(key, e.target.value),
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
      oninput: (e) => set(key, Math.max(0, Math.floor(Number(e.target.value) || 0))),
      ...props,
    });

  const check = (key, label, flag, title, redraw) =>
    h(
      "label",
      { class: "check", title },
      h("input", { type: "checkbox", checked: !!profile()[key], dataset: { field: key }, onchange: (e) => set(key, e.target.checked, redraw) }),
      h("span", null, label),
      h("code", { class: "flag" }, flag),
    );

  const seg = (key, choices, redraw) =>
    h(
      "span",
      { class: "seg" },
      choices.map(([value, label, title]) =>
        h(
          "button",
          { type: "button", class: (profile()[key] ?? "") === value ? "on" : null, title, dataset: { field: key, value }, onclick: () => set(key, value, true) },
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

  const group = (title, hint, ...children) =>
    h("section", { class: "group" }, h("h2", null, title, h("span", { class: "hint" }, hint)), ...children);

  const form = () => {
    const p = profile();
    const model = state.model;
    const environments = [...new Set([...(model.environments ?? []), ...p.environments])];
    return h(
      "div",
      { class: "groups" },
      group(
        "What runs",
        "less to run is the fastest run",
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
          p.environments.length ? null : "None chosen: Gauge uses env/default.",
        ),
        field("tags", "Tags", "--tags", [text("tags", "smoke & !slow"), tagChips("tags")]),
        field("tableRows", "Data table rows", "--table-rows", text("tableRows", "all rows · 1-3 · 1,4"), "The preview's ▶ Row button overrides this."),
        field(
          "scenarios",
          "Scenario names",
          "--scenario",
          h("textarea", {
            rows: 2,
            spellcheck: false,
            value: p.scenarios ?? "",
            placeholder: "one name per line",
            dataset: { field: "scenarios" },
            oninput: (e) => set("scenarios", e.target.value),
          }),
        ),
      ),
      group(
        "Speed",
        "several specifications at once",
        check("parallel", "Run in parallel", "--parallel", "Specifications are divided over several runner processes", true),
        h(
          "div",
          { class: `sub${p.parallel ? "" : " off"}` },
          field("streams", "Streams", "-n", number("streams", "CPU cores", { disabled: !p.parallel })),
          field(
            "strategy",
            "Strategy",
            "--strategy",
            seg("strategy", [
              ["", "lazy", "A stream takes the next specification when it is free"],
              ["eager", "eager", "Specifications are divided before the run starts"],
            ]),
          ),
          field("group", "Only group", "--group", number("group", "all", { disabled: !p.parallel }), "For a CI job that runs one share of -n."),
          field("parallelOnlyTags", "Parallel only for tags", "--only", text("parallelOnlyTags", "experimental", { disabled: !p.parallel })),
        ),
        p.parallel ? null : h("span", { class: "hint" }, "Off: one specification after the other. “Run in Parallel” in the menu still uses these."),
      ),
      group(
        "Failures",
        "flaky scenarios and exit code",
        field("retries", "Runs of a failing scenario", "--max-retries-count", number("retries", "1 (no retry)")),
        field("retryOnlyTags", "Retry only tags", "--retry-only", [text("retryOnlyTags", "flaky"), tagChips("retryOnlyTags")]),
        check("failSafe", "Exit code 0 even with failures", "--fail-safe", "For pipelines that must go on"),
      ),
      group(
        "Order and output",
        "",
        field(
          "sort",
          "Order of specifications",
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
        check("verbose", "Report every step", "--verbose", "Step level reporting on the console"),
        check("installPlugins", "Install missing plugins first", "--install-plugins", ""),
        field("arguments", "More arguments", "", text("arguments", "anything else gauge run takes")),
      ),
    );
  };

  const commandLine = () => {
    const model = state.model;
    return h(
      "div",
      { class: "command" },
      h("span", { class: "prompt" }, "$"),
      h("code", { class: "line", title: "What a run of the whole project executes. A run of a file or a scenario adds its path." }, model.command),
      h("span", { class: "target" }, "+ what you run"),
      h("button", { type: "button", class: "btn small", dataset: { act: "copy" }, onclick: copy }, state.copied ? "Copied" : "Copy"),
    );
  };

  const header = () => {
    const options = state.model.options;
    const p = profile();
    return h(
      "div",
      { class: "bar" },
      h("span", { class: "title", title: state.model.root }, state.model.project),
      h(
        "span",
        { class: "tabs" },
        options.profiles.map((x) =>
          h(
            "button",
            { type: "button", class: `tab${x.id === options.active ? " on" : ""}`, dataset: { profile: x.id }, title: x.id === options.active ? "In use for every run" : "Use this profile", onclick: () => choose(x.id) },
            x.id === options.active ? h("span", { class: "dot" }) : null,
            x.name,
          ),
        ),
        h("button", { type: "button", class: "tab add", dataset: { act: "new" }, title: "New profile", onclick: () => fresh(null) }, "+"),
      ),
      h("span", { class: "spacer" }),
      h("span", { class: "status", id: "status" }),
      h("button", { type: "button", class: "btn run", dataset: { act: "run" }, title: "Run every specification with this profile", onclick: () => send({ op: "run-all", manifest: state.model.manifest }) }, "▶ Run all"),
      h("button", { type: "button", class: "btn", dataset: { act: "debug" }, title: `Debug every specification\n${state.model.debugCommand}`, onclick: () => send({ op: "debug-all", manifest: state.model.manifest }) }, "Debug"),
      h("button", { type: "button", class: "btn", dataset: { act: "failed" }, title: "gauge run --failed: with the options of the run that failed", onclick: () => send({ op: "run-failed", manifest: state.model.manifest }) }, "Rerun failed"),
    );
  };

  const profileRow = () => {
    const options = state.model.options;
    const p = profile();
    return h(
      "div",
      { class: "profile" },
      h("span", { class: "label" }, "Profile"),
      h("input", {
        type: "text",
        class: "name",
        value: p.name,
        maxLength: 60,
        dataset: { field: "name" },
        oninput: (e) => {
          p.name = e.target.value;
          const tab = root.querySelector(`.tab[data-profile="${p.id}"]`);
          if (tab) tab.lastChild.textContent = e.target.value || "…";
          save();
        },
      }),
      h("button", { type: "button", class: "btn small", dataset: { act: "duplicate" }, onclick: () => fresh(p) }, "Duplicate"),
      options.profiles.length > 1
        ? h("button", { type: "button", class: `btn small${state.confirmDelete ? " danger" : ""}`, dataset: { act: "delete" }, onclick: remove }, state.confirmDelete ? `Delete “${p.name}”?` : "Delete")
        : null,
      state.confirmDelete ? h("button", { type: "button", class: "btn small", onclick: () => ((state.confirmDelete = false), render()) }, "Keep") : null,
      h("span", { class: "applies" }, "In use for every Gauge run: gutter ▶, Gauge tree, preview, mind map, Run commands."),
    );
  };

  const status = () => {
    const el = document.getElementById("status");
    if (el) el.textContent = state.saved ? "Saved" : "Saving…";
  };

  /** The command line and the notes again, without touching the field being typed in. */
  const refresh = () => {
    root.querySelector(".command")?.replaceWith(commandLine());
    status();
    const bad = new Map(notes(profile()));
    for (const el of root.querySelectorAll(".field")) {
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
    root.replaceChildren(header(), h("div", { class: "scroll" }, profileRow(), commandLine(), form()));
    root.querySelector(".scroll").scrollTop = scroll;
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
  load();
  // The page may be ready before the plugin is: ask once more if nothing came.
  setTimeout(() => state.model || load(), 1500);
})();
