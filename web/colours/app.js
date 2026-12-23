// The colours of a specification in the editor, chosen part by part. Two columns: the parts
// with the colours to choose from, and a specification drawn with the choices as they are.
// The plugin's code (src/plugin.rs) sends the parts, the choices and the example, and keeps
// what is chosen; this page draws them.
(() => {
  "use strict";

  const api = window.openidea;
  const root = document.getElementById("root");
  const state = { model: null, part: null };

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

  /** A dot in the colour a kind of the editor scheme has. */
  const dot = (kind) => h("span", { class: `dot k-${kind}` });

  const choose = (part, choice) => {
    // Shown at once; the plugin answers with what it kept.
    const own = state.model.parts.find((p) => p.id === part);
    const picked = state.model.choices.find((c) => c.name === choice);
    own.choice = choice;
    own.kind = choice === "Auto" ? own.autoKind : picked.kind;
    render();
    send({ op: "set", part, choice });
  };

  const render = () => {
    const model = state.model;
    if (!model) {
      root.replaceChildren(h("div", { class: "empty" }, "Loading…"));
      return;
    }
    const chosen = model.parts.find((p) => p.id === state.part) ?? model.parts[0];
    state.part = chosen.id;
    const changed = model.parts.filter((p) => p.choice !== "Auto").length;

    const rows = model.parts.map((part) => {
      const on = part.id === chosen.id;
      const row = h(
        "button",
        { class: `part${on ? " on" : ""}`, "data-part": part.id, "aria-pressed": on ? "true" : "false", onclick: () => ((state.part = part.id), render()) },
        dot(part.kind),
        h("span", { class: "name" }, part.title, h("code", null, part.example)),
        h("span", { class: `now${part.choice === "Auto" ? "" : " own"}` }, part.choice === "Auto" ? `Auto · ${part.auto}` : part.choice),
      );
      if (!on) return row;
      const chips = [{ name: "Auto", kind: part.autoKind, note: `Auto (${part.auto})` }, ...model.choices].map((choice) =>
        h(
          "button",
          { class: `chip${part.choice === choice.name ? " on" : ""}`, "data-choice": choice.name, "aria-pressed": part.choice === choice.name ? "true" : "false", onclick: () => choose(part.id, choice.name) },
          dot(choice.kind),
          choice.note ?? choice.name,
        ),
      );
      return [row, h("div", { class: "chips", role: "group", "aria-label": `Colour of ${part.title}` }, chips)];
    });

    const kindOf = Object.fromEntries(model.parts.map((p) => [p.id, p.kind]));
    const lines = model.sample.map((line, at) =>
      h(
        "div",
        { class: "line" },
        h("span", { class: "no" }, String(at + 1)),
        line.length
          ? line.map(([text, part]) =>
              part
                ? h("span", { class: `tok k-${kindOf[part]}${part === chosen.id ? " hit" : ""}`, "data-part": part, title: model.parts.find((p) => p.id === part).title, onclick: () => ((state.part = part), render()) }, text)
                : text,
            )
          : "\u200b",
      ),
    );

    root.replaceChildren(
      h(
        "div",
        { class: "page" },
        h(
          "section",
          { class: "left" },
          h("div", { class: "head" }, h("b", null, "1. Choose a part"), h("span", null, " — here or in the preview. "), h("b", null, "2. Choose its colour.")),
          h("div", { class: "list" }, rows),
          h(
            "div",
            { class: "foot" },
            h("button", { class: "btn", disabled: changed === 0, onclick: () => send({ op: "reset" }) }, "Reset all to Auto"),
            h("span", { class: "muted" }, changed === 0 ? "Everything is on Auto." : `${changed} changed.`),
          ),
        ),
        h(
          "section",
          { class: "right" },
          h("div", { class: "head" }, h("b", null, "Preview"), h("span", null, " — a specification with the colours as chosen now.")),
          h("div", { class: "code", "aria-label": "Preview" }, lines),
          h(
            "div",
            { class: "note" },
            "Saved as you choose. The colours are those of the IDE's editor scheme (Settings › Editor › Color Scheme): this preview draws the default light or dark scheme, the editor draws the scheme in use. An open file shows a change from its next edit.",
          ),
        ),
      ),
    );
    root.querySelector(".part.on")?.scrollIntoView({ block: "nearest" });
  };

  const receive = (raw) => {
    let message;
    try {
      message = typeof raw === "string" ? JSON.parse(raw) : raw;
    } catch {
      return;
    }
    if (message?.op === "data" && Array.isArray(message.parts)) {
      state.model = message;
      render();
    }
  };

  render();
  if (!api) {
    root.replaceChildren(h("div", { class: "empty" }, "This page is shown inside OpenIDEA."));
    return;
  }
  api.onMessage(receive);
  send({ op: "load" });
  setTimeout(() => state.model || send({ op: "load" }), 1500);
})();
