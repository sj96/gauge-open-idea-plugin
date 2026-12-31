// Edit Table: a table of a specification or a concept as a grid.
//
// How it is used, and what the page gives for it (docs/ux/README.md §36):
//   change a value            → click the cell and type
//   one more row / column     → the "+" under the grid / right of the last column
//   something about ONE row   → the handle of that row (its number): insert, duplicate, move, delete
//   something about ONE column→ the handle in that column's header: insert, move, delete
//   a mistake                 → Undo (Ctrl+Z), any number of steps
//   done / not wanted         → Apply / Cancel, which asks before changes are thrown away
// Every control sits on the thing it changes; nothing acts on "where the caret happens to be".
// The plugin's code (src/plugin.rs) sends the cells and writes them; this page edits them.
(() => {
  "use strict";

  const api = window.openidea;
  const root = document.getElementById("root");
  const MAC = /Mac|iPhone|iPad/.test(navigator.platform);
  const MOD = MAC ? "⌘" : "Ctrl+";
  // at: the cell with the caret, row -1 is the header.
  const state = { model: null, header: [], rows: [], first: "", at: { row: 0, column: 0 }, refused: null, undo: [], redo: [], typing: null, asking: false };

  const h = (tag, props, ...children) => {
    const el = document.createElement(tag);
    for (const [key, value] of Object.entries(props ?? {})) {
      if (value == null || value === false) continue;
      if (key === "class") el.className = value;
      else if (key === "html") el.innerHTML = value;
      else if (key.startsWith("on")) el.addEventListener(key.slice(2), value);
      else el.setAttribute(key, value === true ? "" : value);
    }
    for (const child of children.flat(Infinity)) {
      if (child == null || child === false) continue;
      el.append(child.nodeType ? child : document.createTextNode(String(child)));
    }
    return el;
  };
  const svg = (path) => `<svg viewBox="0 0 16 16" width="16" height="16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${path}</svg>`;
  const ICON = {
    more: '<svg viewBox="0 0 16 16" width="16" height="16" fill="currentColor" aria-hidden="true"><circle cx="8" cy="3.5" r="1.3"/><circle cx="8" cy="8" r="1.3"/><circle cx="8" cy="12.5" r="1.3"/></svg>',
    plus: svg('<path d="M8 3v10M3 8h10"/>'),
    undo: svg('<path d="M5.5 3 2.5 6l3 3"/><path d="M2.5 6h7a4 4 0 0 1 0 8H6"/>'),
    redo: svg('<path d="m10.5 3 3 3-3 3"/><path d="M13.500 6h-7a4 4 0 0 0 0 8H10"/>'),
    wrong: svg('<circle cx="8" cy="8" r="6"/><path d="M8 5v3.5M8 11v.01"/>'),
    keys: svg('<rect x="1.5" y="4" width="13" height="8.500" rx="1.500"/><path d="M4 7h.01M6.700 7h.01M9.300 7h.01M12 7h.01M5 9.700h6"/>'),
  };
  const send = (message) => api?.postMessage(JSON.stringify(message));
  const plural = (n, word) => `${n} ${word}${n === 1 ? "" : "s"}`;
  const most = () => ({ rows: state.model?.most?.rows ?? 2000, columns: state.model?.most?.columns ?? 50 });
  const picture = () => JSON.stringify([state.header, state.rows]);
  const dirty = () => picture() !== state.first;

  // What stops the grid from being a table of Gauge (the plugin checks the same on Apply),
  // and the cells it is about: they are marked, and the message leads to the first.
  const problem = () => {
    if (!state.header.length) return { say: "A table needs at least one column.", cells: [] };
    for (let i = 0; i < state.header.length; i += 1) {
      const name = state.header[i].trim();
      if (!name) return { say: `Column ${i + 1} needs a name.`, cells: [[-1, i]] };
      const twin = state.header.findIndex((other, j) => j < i && other.trim() === name);
      if (twin >= 0) return { say: `Two columns are named "${name}". Rename one of them.`, cells: [[-1, twin], [-1, i]] };
    }
    // (A CSV file holds any character; a table written in a specification is cut at |.)
    if (state.model?.kind === "csv") return null;
    const cells = [];
    state.header.forEach((cell, column) => cell.includes("|") && cells.push([-1, column]));
    state.rows.forEach((line, row) => line.forEach((cell, column) => cell.includes("|") && cells.push([row, column])));
    if (cells.length) return { say: "A cell cannot contain the character |.", cells };
    return null;
  };

  const input = (row, column) => root.querySelector(`input[data-row="${row}"][data-column="${column}"]`);
  const focus = (row, column, select = true) => {
    row = Math.max(-1, Math.min(state.rows.length - 1, row));
    column = Math.max(0, Math.min(state.header.length - 1, column));
    state.at = { row, column };
    const el = input(row, column);
    if (el) {
      el.focus({ preventScroll: false });
      if (select) el.select();
    }
    mark();
  };

  // ------------------------------------------------------------------ undo
  const snapshot = () => ({ header: [...state.header], rows: state.rows.map((line) => [...line]), at: { ...state.at } });
  /** Called before every change; typing in one cell is one step. */
  const remember = (typing = null) => {
    if (typing && state.typing === typing) return;
    state.undo.push(snapshot());
    if (state.undo.length > 200) state.undo.shift();
    state.redo = [];
    state.typing = typing;
    state.refused = null;
  };
  const restore = (from, to) => {
    const step = from.pop();
    if (!step) return;
    to.push(snapshot());
    state.header = step.header;
    state.rows = step.rows;
    state.typing = null;
    state.refused = null;
    render();
    focus(step.at.row, step.at.column);
  };
  const undo = () => restore(state.undo, state.redo);
  const redo = () => restore(state.redo, state.undo);

  // ------------------------------------------------------------------ changes
  const redraw = (row, column) => {
    state.typing = null;
    render();
    focus(row, column);
  };
  const insertRow = (at, cells) => {
    if (state.rows.length >= most().rows) return;
    remember();
    state.rows.splice(at, 0, cells ? [...cells] : state.header.map(() => ""));
    redraw(at, cells ? state.at.column : 0);
  };
  const moveRow = (from, by) => {
    const to = from + by;
    if (from < 0 || to < 0 || to >= state.rows.length) return;
    remember();
    [state.rows[from], state.rows[to]] = [state.rows[to], state.rows[from]];
    redraw(to, state.at.column);
  };
  const deleteRow = (at) => {
    if (at < 0 || at >= state.rows.length) return;
    remember();
    state.rows.splice(at, 1);
    redraw(state.rows.length ? Math.min(at, state.rows.length - 1) : -1, state.at.column);
  };
  const insertColumn = (at) => {
    if (state.header.length >= most().columns) return;
    remember();
    state.header.splice(at, 0, "");
    for (const row of state.rows) row.splice(at, 0, "");
    // The caret goes to the name: a column without one cannot be applied.
    redraw(-1, at);
  };
  const moveColumn = (from, by) => {
    const to = from + by;
    if (to < 0 || to >= state.header.length) return;
    remember();
    for (const line of [state.header, ...state.rows]) [line[from], line[to]] = [line[to], line[from]];
    redraw(state.at.row, to);
  };
  const deleteColumn = (at) => {
    if (state.header.length <= 1) return;
    remember();
    state.header.splice(at, 1);
    for (const row of state.rows) row.splice(at, 1);
    redraw(state.at.row, Math.min(at, state.header.length - 1));
  };

  // ------------------------------------------------------------------ menus
  let menu = null;
  const closeMenu = (back = true) => {
    if (!menu) return;
    menu.el.remove();
    menu.owner?.classList.remove("open");
    const owner = menu.owner;
    menu = null;
    if (back) (input(state.at.row, state.at.column) ?? owner)?.focus();
  };
  /** items: [label, shortcut, run, disabled] | "-" | {title} */
  const openMenu = (owner, items, x, y) => {
    closeMenu(false);
    const el = h(
      "div",
      { class: "menu", role: "menu" },
      items.map((item) => {
        if (item === "-") return h("div", { class: "menu-line" });
        if (!Array.isArray(item)) return h("div", { class: "menu-title" }, item.title);
        const [label, shortcut, run, disabled, danger, id] = item;
        return h(
          "button",
          {
            type: "button",
            role: "menuitem",
            class: `menu-item${danger ? " danger" : ""}`,
            disabled,
            "data-do": id,
            onclick: () => {
              closeMenu(false);
              run();
            },
          },
          h("span", null, label),
          shortcut && h("kbd", null, shortcut),
        );
      }),
    );
    document.body.append(el);
    const box = el.getBoundingClientRect();
    el.style.left = `${Math.max(6, Math.min(x, window.innerWidth - box.width - 6))}px`;
    el.style.top = `${Math.max(6, Math.min(y, window.innerHeight - box.height - 6))}px`;
    owner?.classList.add("open");
    menu = { el, owner };
    el.querySelector("button:not(:disabled)")?.focus();
  };
  const under = (owner) => {
    const box = owner.getBoundingClientRect();
    return [box.left, box.bottom + 2];
  };
  const rowItems = (row) => [
    ["Insert row above", null, () => insertRow(row), false, false, "row-above"],
    ["Insert row below", null, () => insertRow(row + 1), false, false, "row-below"],
    ["Duplicate row", null, () => insertRow(row + 1, state.rows[row]), false, false, "row-duplicate"],
    "-",
    ["Move up", "Alt+↑", () => moveRow(row, -1), row === 0, false, "row-up"],
    ["Move down", "Alt+↓", () => moveRow(row, 1), row === state.rows.length - 1, false, "row-down"],
    "-",
    ["Delete row", null, () => deleteRow(row), false, true, "row-delete"],
  ];
  const columnItems = (column) => [
    ["Insert column left", null, () => insertColumn(column), false, false, "column-left"],
    ["Insert column right", null, () => insertColumn(column + 1), false, false, "column-right"],
    "-",
    ["Move left", "Alt+←", () => moveColumn(column, -1), column === 0, false, "column-move-left"],
    ["Move right", "Alt+→", () => moveColumn(column, 1), column === state.header.length - 1, false, "column-move-right"],
    "-",
    ["Delete column", null, () => deleteColumn(column), state.header.length <= 1, true, "column-delete"],
  ];
  const nameOf = (column) => state.header[column]?.trim() || `column ${column + 1}`;
  const rowMenu = (row, owner) => openMenu(owner, rowItems(row), ...under(owner));
  const columnMenu = (column, owner) => openMenu(owner, columnItems(column), ...under(owner));
  const shortcuts = (owner) => {
    const box = owner.getBoundingClientRect();
    const el = h(
      "div",
      { class: "menu keys-list", role: "dialog", "aria-label": "Keyboard shortcuts" },
      [
        ["Next cell / previous cell", "Tab / Shift+Tab"],
        ["Cell below (a new row after the last)", "Enter"],
        ["Cell above / below", "↑ / ↓"],
        ["Move the row", "Alt+↑ / Alt+↓"],
        ["Move the column", "Alt+← / Alt+→"],
        ["Undo / redo", `${MOD}Z / ${MOD}${MAC ? "⇧Z" : "Y"}`],
        ["Apply", `${MOD}Enter`],
        ["Menu of the row and the column", "Right-click a cell"],
        ["Fill from a spreadsheet", "Paste copied cells"],
      ].map(([what, key]) => h("div", { class: "key-line" }, h("span", null, what), h("kbd", null, key))),
    );
    closeMenu(false);
    document.body.append(el);
    const size = el.getBoundingClientRect();
    el.style.left = `${Math.max(6, Math.min(box.left, window.innerWidth - size.width - 6))}px`;
    el.style.top = `${Math.max(6, box.top - size.height - 6)}px`;
    owner.classList.add("open");
    menu = { el, owner };
  };
  document.addEventListener("mousedown", (event) => {
    if (menu && !menu.el.contains(event.target) && !menu.owner?.contains(event.target)) closeMenu(false);
  });

  // ------------------------------------------------------------------ what the page says
  const mark = () => {
    for (const el of root.querySelectorAll(".in-row, .in-column")) el.classList.remove("in-row", "in-column");
    for (const el of root.querySelectorAll(`[data-cell-row="${state.at.row}"]`)) el.classList.add("in-row");
    for (const el of root.querySelectorAll(`[data-cell-column="${state.at.column}"]`)) el.classList.add("in-column");
    const wrong = problem();
    for (const el of root.querySelectorAll(".bad")) el.classList.remove("bad");
    for (const [row, column] of wrong?.cells ?? []) input(row, column)?.parentElement.classList.add("bad");
    const size = root.querySelector(".size");
    if (size) size.textContent = `${plural(state.header.length, "column")} × ${plural(state.rows.length, "row")}`;
    const status = root.querySelector(".status");
    if (status) {
      const say = state.refused ?? wrong?.say;
      status.replaceChildren(
        say ? h("span", { class: "status-icon", html: ICON.wrong }) : h("span", { class: `dot${dirty() || state.model?.new ? " on" : ""}` }),
        say ?? (state.model?.new ? "The file is not created yet" : dirty() ? "Changes not written to the file yet" : "No changes"),
      );
      status.classList.toggle("wrong", say != null);
      status.classList.toggle("link", !state.refused && !!wrong?.cells.length);
    }
    tellSoon();
    const apply = root.querySelector(".apply");
    if (apply) apply.disabled = wrong != null;
    const set = (css, off) => {
      const el = root.querySelector(css);
      if (el) el.disabled = off;
    };
    set(".undo", !state.undo.length);
    set(".redo", !state.redo.length);
    set(".add-row", state.rows.length >= most().rows);
    set(".add-column", state.header.length >= most().columns);
  };

  // Cells copied in a spreadsheet (lines of tab-separated text) fill the grid from the caret.
  const paste = (event) => {
    const text = event.clipboardData?.getData("text/plain") ?? "";
    if (!/[\t\n]/.test(text.replace(/\r?\n$/, ""))) return;
    event.preventDefault();
    remember();
    const lines = text.replace(/\r/g, "").replace(/\n$/, "").split("\n").map((line) => line.split("\t"));
    const { row, column } = state.at;
    const width = Math.min(most().columns, Math.max(state.header.length, column + Math.max(...lines.map((l) => l.length))));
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
    const arrow = { ArrowUp: [-1, 0], ArrowDown: [1, 0], ArrowLeft: [0, -1], ArrowRight: [0, 1] }[event.key];
    if (event.key === "Enter" && (event.ctrlKey || event.metaKey)) return;
    if (event.altKey && arrow) {
      event.preventDefault();
      if (arrow[0]) moveRow(row, arrow[0]);
      else moveColumn(column, arrow[1]);
    } else if (event.key === "Enter" || event.key === "ArrowDown") {
      event.preventDefault();
      // Enter in the last row goes on in a new row, as in a spreadsheet.
      if (row === state.rows.length - 1 && event.key === "Enter") {
        const keep = column;
        insertRow(row + 1);
        focus(row + 1, keep);
      } else focus(row + 1, column);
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
      else insertRow(row + 1);
    }
  };

  // What is in the grid and not in the file is told to the plugin as it is typed: the
  // dialog's own close button closes at once, and the plugin then opens it again with
  // these changes and the question (they were lost without a word).
  let told = false;
  let telling = 0;
  // Left with Discard: the closing page loses the focus, and must not say "changes" again.
  let leaving = false;
  const tell = () => {
    clearTimeout(telling);
    telling = 0;
    if (!state.model || state.model.error || leaving) return;
    if (dirty()) send({ op: "draft", header: state.header, rows: state.rows });
    else if (told) send({ op: "draft", clean: true });
    told = dirty();
  };
  const tellSoon = () => {
    if (!telling) telling = setTimeout(tell, 150);
  };
  window.addEventListener("blur", tell);
  document.addEventListener("visibilitychange", tell);

  const apply = () => {
    if (problem()) return mark();
    send({ op: "apply", header: state.header, rows: state.rows });
  };
  const close = () => {
    // Closed on purpose: nothing to ask about afterwards.
    clearTimeout(telling);
    leaving = true;
    send({ op: "discard" });
    // The window is closed once the plugin has heard that: the IDE tells the plugin of a
    // closed dialog on another way, and where that word came first the dialog was opened
    // again with the changes just discarded.
    if (!shutting) shutting = setTimeout(shut, 1500);
  };
  let shutting = 0;
  const shut = () => {
    clearTimeout(shutting);
    shutting = 0;
    return api?.dialog?.close ? api.dialog.close() : window.close();
  };
  /** Cancel: what was typed is not thrown away without a question. */
  const cancel = () => {
    if (!dirty()) return close();
    state.asking = true;
    foot();
    root.querySelector(".keep")?.focus();
  };

  const cell = (row, column, value) =>
    h("input", {
      type: "text",
      spellcheck: "false",
      autocomplete: "off",
      value,
      "data-row": row,
      "data-column": column,
      "aria-label": row < 0 ? `Name of column ${column + 1}` : `Row ${row + 1}, ${nameOf(column)}`,
      placeholder: row < 0 ? "Column name" : "",
      onbeforeinput: () => remember(`${row},${column}`),
      oninput: (event) => {
        (row < 0 ? state.header : state.rows[row])[column] = event.target.value;
        mark();
      },
      onfocus: () => {
        if (state.at.row !== row || state.at.column !== column) state.typing = null;
        state.at = { row, column };
        mark();
      },
    });
  const icon = (css, name, title, run, more) => h("button", { type: "button", class: css, title, "aria-label": title, html: ICON[name], onclick: run, ...more });

  const foot = () => {
    const el = root.querySelector(".foot");
    if (!el) return;
    if (state.asking) {
      el.replaceChildren(
        h("span", { class: "ask" }, state.reopened ? "The dialog was closed with changes that are not written. Discard them?" : "Discard the changes to this table?"),
        h("span", { class: "fill" }),
        h(
          "button",
          {
            type: "button",
            class: "button keep",
            onclick: () => {
              state.asking = false;
              state.reopened = false;
              foot();
              focus(state.at.row, state.at.column, false);
            },
          },
          "Keep editing",
        ),
        h("button", { type: "button", class: "button discard danger", onclick: close }, "Discard"),
      );
      mark();
      return;
    }
    el.replaceChildren(
      h("button", {
        type: "button",
        class: "status",
        title: "Go to the cell",
        onclick: () => {
          const first = problem()?.cells[0];
          if (first) focus(first[0], first[1]);
        },
      }),
      h("span", { class: "fill" }),
      h("button", { type: "button", class: "shortcuts", onclick: (event) => (menu?.owner === event.currentTarget ? closeMenu() : shortcuts(event.currentTarget)) }, h("span", { html: ICON.keys }), "Shortcuts"),
      h("button", { type: "button", class: "button cancel", onclick: cancel }, "Cancel"),
      h("button", { type: "button", class: "button apply primary", onclick: apply, title: `Write the table to the file (${MOD}Enter)` }, state.model?.new ? "Create file" : "Apply"),
    );
    mark();
  };

  const render = () => {
    const model = state.model;
    closeMenu(false);
    const scroll = root.querySelector(".sheet");
    const [left, top] = [scroll?.scrollLeft ?? 0, scroll?.scrollTop ?? 0];
    root.replaceChildren();
    if (!model) return root.append(h("div", { class: "empty" }, "Reading the table…"));
    if (model.error) return root.append(h("div", { class: "empty" }, model.error), h("div", { class: "foot" }, h("span", { class: "fill" }), h("button", { type: "button", class: "button cancel", onclick: close }, "Close")));
    const columns = state.header.length;
    root.append(
      h(
        "div",
        { class: "top" },
        h("div", { class: "what" }, h("span", { class: "file", title: model.file }, model.file), h("span", { class: "muted" }, model.kind === "csv" ? "CSV file" : `line ${model.line}`), h("span", { class: "size" })),
        h("div", { class: "history" }, icon("icon-button undo", "undo", `Undo (${MOD}Z)`, undo), icon("icon-button redo", "redo", `Redo (${MOD}${MAC ? "⇧Z" : "Y"})`, redo)),
      ),
      // What Apply will do that the grid does not show: said before, not found out after.
      model.notes?.length ? h("div", { class: "notes" }, model.notes.map((note) => h("div", { class: "note" }, h("span", { class: "note-icon", html: ICON.wrong }), note))) : "",
      h(
        "div",
        { class: "sheet", onkeydown: keys, onpaste: paste },
        h(
          "table",
          { class: "grid" },
          h(
            "thead",
            null,
            h(
              "tr",
              null,
              h("th", { class: "no corner" }),
              state.header.map((name, column) =>
                h(
                  "th",
                  { class: "name", "data-cell-column": column, "data-cell-row": -1 },
                  cell(-1, column, name),
                  icon("handle column-menu", "more", `Column "${nameOf(column)}": insert, move, delete`, (event) => columnMenu(column, event.currentTarget), { "data-column": column, "aria-haspopup": "menu" }),
                ),
              ),
              h("th", { class: "add" }, icon("add-column", "plus", "Add a column", () => insertColumn(state.header.length))),
            ),
          ),
          h(
            "tbody",
            {
              oncontextmenu: (event) => {
                const el = event.target.closest("td")?.querySelector("input");
                if (!el) return;
                event.preventDefault();
                const [row, column] = [Number(el.dataset.row), Number(el.dataset.column)];
                focus(row, column, false);
                openMenu(null, [{ title: `Row ${row + 1}` }, ...rowItems(row), { title: `Column "${nameOf(column)}"` }, ...columnItems(column)], event.clientX, event.clientY);
              },
            },
            state.rows.map((line, row) =>
              h(
                "tr",
                null,
                h(
                  "td",
                  { class: "no", "data-cell-row": row },
                  h("button", { type: "button", class: "handle row-menu", "data-row": row, title: `Row ${row + 1}: insert, duplicate, move, delete`, "aria-haspopup": "menu", onclick: (event) => rowMenu(row, event.currentTarget) }, h("span", { class: "number" }, row + 1), h("span", { class: "dots", html: ICON.more })),
                ),
                state.header.map((_, column) => h("td", { "data-cell-row": row, "data-cell-column": column }, cell(row, column, line[column] ?? ""))),
                h("td", { class: "add" }),
              ),
            ),
          ),
          h(
            "tfoot",
            null,
            h("tr", null, h("td", { class: "no" }), h("td", { colspan: columns }, h("button", { type: "button", class: "add-row", onclick: () => insertRow(state.rows.length) }, h("span", { html: ICON.plus }), state.rows.length ? "Add row" : "Add the first row")), h("td", { class: "add" })),
          ),
        ),
      ),
      h("div", { class: "foot" }),
    );
    foot();
    const sheet = root.querySelector(".sheet");
    sheet.scrollLeft = left;
    sheet.scrollTop = top;
  };

  const show = (model) => {
    state.model = model;
    leaving = false;
    state.header = [...(model.header ?? [])];
    state.rows = (model.rows ?? []).map((line) => state.header.map((_, i) => line[i] ?? ""));
    state.first = picture();
    Object.assign(state, { refused: null, undo: [], redo: [], typing: null, asking: false, reopened: false });
    // Opened again after its close button was pressed on unwritten changes.
    if (model.draft) {
      state.header = [...model.draft.header];
      state.rows = model.draft.rows.map((line) => state.header.map((_, i) => line[i] ?? ""));
      state.asking = true;
      state.reopened = true;
      told = true;
    }
    render();
    if (state.asking) root.querySelector(".keep")?.focus();
    else if (!model.error && state.header.length) focus(state.rows.length ? 0 : -1, 0);
  };

  document.addEventListener("keydown", (event) => {
    const mod = event.ctrlKey || event.metaKey;
    if (menu) {
      const items = [...menu.el.querySelectorAll("button:not(:disabled)")];
      const at = items.indexOf(document.activeElement);
      if (event.key === "Escape") closeMenu();
      else if (event.key === "ArrowDown" && items.length) items[(at + 1) % items.length].focus();
      else if (event.key === "ArrowUp" && items.length) items[(at - 1 + items.length) % items.length].focus();
      else if (event.key === "Tab") closeMenu();
      else return;
      event.preventDefault();
      event.stopPropagation();
      return;
    }
    if (!state.model || state.model.error) return;
    if (event.key === "Enter" && mod) {
      event.preventDefault();
      apply();
    } else if (mod && !event.altKey && event.key.toLowerCase() === "z") {
      event.preventDefault();
      if (event.shiftKey) redo();
      else undo();
    } else if (mod && !event.altKey && event.key.toLowerCase() === "y") {
      event.preventDefault();
      redo();
    } else if (event.key === "Escape") {
      event.preventDefault();
      if (state.asking) root.querySelector(".keep")?.click();
      else cancel();
    }
  }, true);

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
    else if (message.op === "left") shut();
    else if (message.op === "refused") {
      state.refused = message.error;
      mark();
    }
  });
  render();
  send({ op: "load" });
})();
