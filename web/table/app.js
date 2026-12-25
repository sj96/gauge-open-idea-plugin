// Edit Table: a table of a specification or a concept as a grid. The cells are typed in as
// in a spreadsheet; rows and columns are added, moved and removed with the buttons above the
// grid, which act on the row and the column of the cell the caret is in. Apply writes the
// table back to the file, lined up as `gauge format` writes it.
// The plugin's code (src/plugin.rs) sends the cells and writes them; this page edits them.
(() => {
  "use strict";

  const api = window.openidea;
  const root = document.getElementById("root");
  // at: the cell with the caret, row -1 is the header.
  const state = { model: null, header: [], rows: [], at: { row: 0, column: 0 }, refused: null, dirty: false };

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
  const plural = (n, word) => `${n} ${word}${n === 1 ? "" : "s"}`;

  // What stops the grid from being a table of Gauge (the plugin checks the same on Apply).
  const problem = () => {
    if (!state.header.length) return "A table needs at least one column.";
    for (let i = 0; i < state.header.length; i += 1) {
      const name = state.header[i].trim();
      if (!name) return `Column ${i + 1} has no name: type one in the first line.`;
      if (state.header.slice(0, i).some((other) => other.trim() === name)) return `Two columns are named "${name}".`;
    }
    if ([...state.header, ...state.rows.flat()].some((cell) => cell.includes("|"))) return "A cell cannot contain the character |.";
    return null;
  };

  const input = (row, column) => root.querySelector(`input[data-row="${row}"][data-column="${column}"]`);
  const focus = (row, column, select = true) => {
    row = Math.max(-1, Math.min(state.rows.length - 1, row));
    column = Math.max(0, Math.min(state.header.length - 1, column));
    state.at = { row, column };
    const el = input(row, column);
    if (el) {
      el.focus();
      if (select) el.select();
    }
    mark();
  };

  // The row and the column of the caret are tinted, and the buttons say what they act on.
  const mark = () => {
    for (const el of root.querySelectorAll("td.in-row, td.in-column, th.in-column, th.in-row")) el.classList.remove("in-row", "in-column");
    for (const el of root.querySelectorAll(`[data-cell-row="${state.at.row}"]`)) el.classList.add("in-row");
    for (const el of root.querySelectorAll(`[data-cell-column="${state.at.column}"]`)) el.classList.add("in-column");
    const where = root.querySelector(".where");
    if (where) {
      const name = state.header[state.at.column]?.trim() || `column ${state.at.column + 1}`;
      where.textContent = state.at.row < 0 ? `Caret: the header, column "${name}"` : `Caret: row ${state.at.row + 1}, column "${name}"`;
    }
    for (const button of root.querySelectorAll("button[data-needs-row]")) button.disabled = state.at.row < 0 && button.dataset.needsRow === "body";
    const status = root.querySelector(".status");
    if (status) {
      const wrong = state.refused ?? problem();
      status.textContent = wrong ?? `${plural(state.header.length, "column")}, ${plural(state.rows.length, "row")}`;
      status.classList.toggle("wrong", wrong != null);
      const apply = root.querySelector(".apply");
      if (apply) apply.disabled = problem() != null;
    }
  };

  const changed = () => {
    state.dirty = true;
    state.refused = null;
  };

  const tools = {
    "row-above": () => insertRow(Math.max(0, state.at.row)),
    "row-below": () => insertRow(state.at.row + 1),
    "row-up": () => moveRow(-1),
    "row-down": () => moveRow(1),
    "row-delete": () => {
      if (state.at.row < 0) return;
      state.rows.splice(state.at.row, 1);
      redraw(Math.min(state.at.row, state.rows.length - 1), state.at.column);
    },
    "column-left": () => insertColumn(state.at.column),
    "column-right": () => insertColumn(state.at.column + 1),
    "column-move-left": () => moveColumn(-1),
    "column-move-right": () => moveColumn(1),
    "column-delete": () => {
      if (state.header.length <= 1) return;
      const at = state.at.column;
      state.header.splice(at, 1);
      for (const row of state.rows) row.splice(at, 1);
      redraw(state.at.row, Math.min(at, state.header.length - 1));
    },
  };
  const insertRow = (at) => {
    if (state.rows.length >= (state.model?.most?.rows ?? 2000)) return;
    state.rows.splice(at, 0, state.header.map(() => ""));
    redraw(at, state.at.column);
  };
  const moveRow = (by) => {
    const from = state.at.row;
    const to = from + by;
    if (from < 0 || to < 0 || to >= state.rows.length) return;
    [state.rows[from], state.rows[to]] = [state.rows[to], state.rows[from]];
    redraw(to, state.at.column);
  };
  const insertColumn = (at) => {
    if (state.header.length >= (state.model?.most?.columns ?? 50)) return;
    state.header.splice(at, 0, "");
    for (const row of state.rows) row.splice(at, 0, "");
    redraw(-1, at);
  };
  const moveColumn = (by) => {
    const from = state.at.column;
    const to = from + by;
    if (to < 0 || to >= state.header.length) return;
    for (const line of [state.header, ...state.rows]) [line[from], line[to]] = [line[to], line[from]];
    redraw(state.at.row, to);
  };
  const redraw = (row, column) => {
    changed();
    render();
    focus(row, column);
  };

  // Cells copied in a spreadsheet (lines of tab-separated text) fill the grid from the caret.
  const paste = (event) => {
    const text = event.clipboardData?.getData("text/plain") ?? "";
    if (!/[\t\n]/.test(text.replace(/\r?\n$/, ""))) return;
    event.preventDefault();
    const lines = text.replace(/\r/g, "").replace(/\n$/, "").split("\n").map((line) => line.split("\t"));
    const { row, column } = state.at;
    const width = Math.min(50, Math.max(state.header.length, column + Math.max(...lines.map((l) => l.length))));
    while (state.header.length < width) {
      state.header.push("");
      for (const line of state.rows) line.push("");
    }
    lines.forEach((cells, i) => {
      const target = row + i;
      if (target >= state.rows.length) state.rows.push(state.header.map(() => ""));
      const line = target < 0 ? state.header : state.rows[target];
      cells.forEach((cell, j) => {
        if (column + j < width) line[column + j] = cell.trim();
      });
    });
    redraw(row, column);
  };

  const keys = (event) => {
    const el = event.target;
    if (!(el instanceof HTMLInputElement) || el.dataset.row == null) return;
    const [row, column] = [Number(el.dataset.row), Number(el.dataset.column)];
    const last = state.header.length - 1;
    if (event.key === "Enter" && (event.ctrlKey || event.metaKey)) return;
    if (event.key === "Enter" || event.key === "ArrowDown") {
      event.preventDefault();
      // Enter in the last row goes on in a new row, as in a spreadsheet.
      if (row === state.rows.length - 1 && event.key === "Enter") insertRow(row + 1);
      else focus(row + 1, column);
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      focus(row - 1, column);
    } else if (event.key === "Tab") {
      event.preventDefault();
      if (event.shiftKey) {
        if (column > 0) focus(row, column - 1);
        else if (row > -1) focus(row - 1, last);
      } else if (column < last) focus(row, column + 1);
      else if (row < state.rows.length - 1) focus(row + 1, 0);
      else {
        insertRow(row + 1);
        focus(row + 1, 0);
      }
    }
  };

  const apply = () => {
    if (problem()) return mark();
    send({ op: "apply", header: state.header, rows: state.rows });
  };
  const close = () => (api?.dialog?.close ? api.dialog.close() : window.close());

  const cell = (row, column, value) =>
    h("input", {
      type: "text",
      spellcheck: "false",
      autocomplete: "off",
      value,
      "data-row": row,
      "data-column": column,
      "aria-label": row < 0 ? `Name of column ${column + 1}` : `Row ${row + 1}, column ${column + 1}`,
      placeholder: row < 0 ? "column name" : "",
      oninput: (event) => {
        (row < 0 ? state.header : state.rows[row])[column] = event.target.value;
        changed();
        mark();
      },
      onfocus: () => {
        state.at = { row, column };
        mark();
      },
    });

  const tool = (id, label, title, needs) => h("button", { type: "button", class: "tool", "data-tool": id, "data-needs-row": needs ?? "any", title, onmousedown: (e) => e.preventDefault(), onclick: () => tools[id]() }, label);

  const render = () => {
    const model = state.model;
    root.replaceChildren();
    if (!model) return root.append(h("div", { class: "empty" }, "Reading the table…"));
    if (model.error) return root.append(h("div", { class: "empty" }, model.error));
    root.append(
      h("div", { class: "top" }, h("span", { class: "file" }, model.file), h("span", { class: "muted" }, ` · the table at line ${model.line}`), h("span", { class: "where muted" })),
      h(
        "div",
        { class: "tools" },
        h("span", { class: "group-name" }, "Row"),
        tool("row-above", "Insert above", "Insert an empty row above the caret's row", "any"),
        tool("row-below", "Insert below", "Insert an empty row below the caret's row", "any"),
        tool("row-up", "Move up", "Move the caret's row one up", "body"),
        tool("row-down", "Move down", "Move the caret's row one down", "body"),
        tool("row-delete", "Delete", "Delete the caret's row", "body"),
      ),
      h(
        "div",
        { class: "tools" },
        h("span", { class: "group-name" }, "Column"),
        tool("column-left", "Insert left", "Insert an empty column left of the caret's column"),
        tool("column-right", "Insert right", "Insert an empty column right of the caret's column"),
        tool("column-move-left", "Move left", "Move the caret's column one to the left"),
        tool("column-move-right", "Move right", "Move the caret's column one to the right"),
        tool("column-delete", "Delete", "Delete the caret's column"),
      ),
      h(
        "div",
        { class: "sheet", onkeydown: keys, onpaste: paste },
        h(
          "table",
          { class: "grid" },
          h("thead", null, h("tr", null, h("th", { class: "no" }, ""), state.header.map((name, column) => h("th", { "data-cell-column": column, "data-cell-row": -1 }, cell(-1, column, name))))),
          h(
            "tbody",
            null,
            state.rows.map((line, row) => h("tr", null, h("td", { class: "no", "data-cell-row": row }, row + 1), state.header.map((_, column) => h("td", { "data-cell-row": row, "data-cell-column": column }, cell(row, column, line[column] ?? ""))))),
          ),
        ),
        h("button", { type: "button", class: "add-row", onclick: () => insertRow(state.rows.length) }, "+ Add row"),
      ),
      h(
        "div",
        { class: "foot" },
        h("span", { class: "status" }),
        h("span", { class: "keys muted" }, "Tab: next cell · Enter: cell below · paste cells from a spreadsheet"),
        h("button", { type: "button", class: "cancel", onclick: close }, "Cancel"),
        h("button", { type: "button", class: "apply primary", onclick: apply, title: "Write the table to the file (Ctrl+Enter)" }, "Apply"),
      ),
    );
    mark();
  };

  const show = (model) => {
    state.model = model;
    state.header = [...(model.header ?? [])];
    state.rows = (model.rows ?? []).map((line) => state.header.map((_, i) => line[i] ?? ""));
    state.refused = null;
    state.dirty = false;
    render();
    if (!model.error && state.header.length) focus(state.rows.length ? 0 : -1, 0);
  };

  document.addEventListener("keydown", (event) => {
    if (event.key === "Enter" && (event.ctrlKey || event.metaKey)) {
      event.preventDefault();
      apply();
    }
  });

  if (!api) {
    // Opened outside the IDE (a look at the page): an example.
    show({ file: "login.spec", line: 3, header: ["name", "words"], rows: [["amy", "Hello, amy"], ["bo", "Hi"]], most: { rows: 2000, columns: 50 } });
    return;
  }
  api.onMessage((raw) => {
    let message;
    try {
      message = typeof raw === "string" ? JSON.parse(raw) : raw;
    } catch {
      return;
    }
    if (message.op === "data") show(message);
    else if (message.op === "applied") close();
    else if (message.op === "refused") {
      state.refused = message.error;
      mark();
    }
  });
  render();
  send({ op: "load" });
})();
