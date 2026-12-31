// The colours of a specification in the editor, laid out as the colour scheme page of
// IntelliJ: the scheme on top, the elements on the left, the colour of the chosen element
// on the right, a preview below. An element inherits the colour of the IDE's editor scheme
// until it is given a colour of its own, for the light scheme or for the dark one.
// The plugin's code (src/plugin.rs) sends the elements and the example and keeps the
// colours; this page draws them.
(() => {
  "use strict";

  const api = window.openidea;
  const root = document.getElementById("root");
  const ideScheme = () => (document.documentElement.dataset.theme === "dark" ? "dark" : "light");
  // mode: what the editor uses (auto follows the IDE's theme); scheme: the one shown and edited.
  const state = { model: null, part: null, mode: "auto", scheme: ideScheme() };

  const h = (tag, props, ...children) => {
    const el = document.createElement(tag);
    for (const [key, value] of Object.entries(props ?? {})) {
      if (value == null || value === false) continue;
      if (key === "class") el.className = value;
      else if (key.startsWith("on")) el.addEventListener(key.slice(2), value);
      else el.setAttribute(key, value === true ? "" : value);
    }
    for (const child of children.flat(Infinity)) {
      if (child == null || child === false) continue;
      el.append(child.nodeType ? child : document.createTextNode(String(child)));
    }
    return el;
  };
  const send = (message) => api?.postMessage(JSON.stringify(message));
  const colourOf = (part) => part.own[state.scheme] ?? part.ide[state.scheme];

  const give = (part, colour) => {
    // Shown at once; the plugin answers with what it kept.
    part.own[state.scheme] = colour;
    send({ op: "set", part: part.id, scheme: state.scheme, colour });
  };

  const render = () => {
    const model = state.model;
    if (!model) {
      root.replaceChildren(h("div", { class: "empty" }, "Loading…"));
      return;
    }
    const chosen = model.parts.find((p) => p.id === state.part) ?? model.parts[0];
    state.part = chosen.id;
    const inherited = chosen.own[state.scheme] == null;
    const changed = model.parts.filter((p) => p.own.light != null || p.own.dark != null).length;

    const now = ideScheme() === "dark" ? "Dark" : "Light";
    const modes = [
      ["auto", `Auto · IDE theme (${now})`],
      ["light", "Light"],
      ["dark", "Dark"],
    ];
    const pick = (mode) => {
      state.mode = mode;
      state.scheme = mode === "auto" ? ideScheme() : mode;
      send({ op: "scheme", mode });
      render();
    };
    const scheme = h(
      "div",
      { class: "scheme" },
      h("span", { class: "label" }, "Scheme"),
      h(
        "span",
        { class: "segs" },
        modes.map(([mode, title]) =>
          h("button", { class: `seg${state.mode === mode ? " on" : ""}`, "data-mode": mode, "aria-pressed": String(state.mode === mode), onclick: () => pick(mode) }, title),
        ),
      ),
      h(
        "span",
        { class: "hint" },
        state.mode === "auto"
          ? `The editor follows the IDE's theme.`
          : `The editor always uses the ${state.scheme === "dark" ? "Dark" : "Light"} colours.`,
      ),
    );

    const list = h(
      "div",
      { class: "list", role: "listbox", "aria-label": "Elements" },
      h("div", { class: "caption" }, "Elements"),
      model.parts.map((part) => {
        const own = part.own[state.scheme];
        return h(
          "button",
          { class: `part${part.id === chosen.id ? " on" : ""}`, role: "option", "data-part": part.id, "aria-selected": String(part.id === chosen.id), onclick: () => ((state.part = part.id), render()) },
          h("span", { class: "dot", style: `background:${colourOf(part)}` }),
          h("span", { class: "name" }, part.title),
          // (The name the IDE's scheme has for it, "Keyword" or "Punctuation", is a word of
          // programmers: it is said once, at the chosen element, as where the colour comes from.)
          h("span", { class: `from${own != null ? " own" : ""}` }, own != null ? own : "IDE colour"),
        );
      }),
    );

    const picker = h("input", {
      type: "color",
      id: "colour",
      value: colourOf(chosen),
      disabled: inherited,
      "aria-label": "Foreground",
      oninput: (e) => {
        chosen.own[state.scheme] = e.target.value;
        paint();
      },
      onchange: (e) => (give(chosen, e.target.value), render()),
    });
    const hex = h("input", {
      type: "text",
      id: "hex",
      value: colourOf(chosen),
      disabled: inherited,
      maxlength: "7",
      spellcheck: "false",
      "aria-label": "Foreground as #rrggbb",
      onchange: (e) => {
        const value = e.target.value.trim().toLowerCase();
        if (/^#[0-9a-f]{6}$/.test(value)) give(chosen, value);
        render();
      },
    });
    const props = h(
      "div",
      { class: "props" },
      h("div", { class: "caption" }, chosen.title, h("span", { class: "sub" }, ` — ${state.scheme === "dark" ? "Dark" : "Light"} scheme`)),
      h(
        "div",
        { class: "fields" },
        h(
          "label",
          { class: "check" },
          h("input", {
            type: "checkbox",
            id: "inherit",
            checked: inherited,
            onchange: (e) => (give(chosen, e.target.checked ? null : chosen.ide[state.scheme]), render()),
          }),
          h("span", null, "Use the IDE's colour", h("span", { class: "sub" }, ` (its colour scheme calls it “${chosen.inherits}”)`)),
        ),
        h("label", { class: `row${inherited ? " off" : ""}` }, h("span", { class: "label" }, "Foreground"), picker, hex),
      ),
    );

    const code = h(
      "div",
      { class: `code ${state.scheme}`, "aria-label": "Preview" },
      model.sample.map((line, at) =>
        h(
          "div",
          { class: "line" },
          h("span", { class: "no" }, String(at + 1)),
          h(
            "span",
            { class: "text" },
            line.map(([text, part]) =>
              part ? h("span", { class: `tok${part === chosen.id ? " hit" : ""}`, "data-part": part, title: model.parts.find((p) => p.id === part)?.title, onclick: () => ((state.part = part), render()) }, text) : text,
            ),
          ),
        ),
      ),
    );

    root.replaceChildren(
      scheme,
      h(
        "div",
        { class: "main" },
        list,
        h("div", { class: "side" }, props, h("div", { class: "caption preview" }, "Preview", h("span", { class: "sub" }, " — click a word to choose its element")), code),
      ),
      h(
        "div",
        { class: "foot" },
        h("button", { class: "reset", disabled: changed === 0, onclick: () => send({ op: "reset" }) }, "Reset all to the IDE's colours"),
        h("span", { class: "hint" }, changed === 0 ? "Every element uses the IDE's colours." : `${changed} with a colour of their own.`, " A colour is saved as soon as it is chosen. A file that is open shows it at the next change in that file, or when it is opened again."),
        // A way out that says so: the dialog had only the × of its title bar.
        h("button", { class: "done primary", onclick: () => (api?.dialog?.close ? api.dialog.close() : window.close()) }, "Done"),
      ),
    );
    paint();
  };

  /** The colours of the preview and of the dots, as they are now. */
  const paint = () => {
    for (const part of state.model.parts) {
      for (const el of root.querySelectorAll(`.tok[data-part="${part.id}"]`)) el.style.color = colourOf(part);
      const dot = root.querySelector(`.part[data-part="${part.id}"] .dot`);
      if (dot) dot.style.background = colourOf(part);
    }
  };

  api?.onMessage((raw) => {
    let message;
    try {
      message = typeof raw === "string" ? JSON.parse(raw) : raw;
    } catch {
      return;
    }
    if (!message?.parts) return;
    state.model = message;
    state.mode = ["light", "dark"].includes(message.mode) ? message.mode : "auto";
    state.scheme = state.mode === "auto" ? ideScheme() : state.mode;
    render();
  });
  // The IDE does not tell a plugin its theme: the page does, now and when it changes.
  const tell = () => send({ op: "theme", theme: ideScheme() });
  new MutationObserver(() => {
    tell();
    if (state.mode === "auto") state.scheme = ideScheme();
    render();
  }).observe(document.documentElement, { attributes: true, attributeFilter: ["data-theme"] });
  render();
  tell();
  send({ op: "load", id: "colours" });
})();
