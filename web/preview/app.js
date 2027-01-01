// The preview of a Gauge specification: its scenarios and steps as they run, filled with
// the row of the data table the user picks. The plugin's code sends what to show
// (src/preview.rs); this page only asks for it and draws it.
(() => {
  "use strict";

  const api = window.openidea;
  const root = document.getElementById("root");

  const t = (text, ...args) => {
    return text.replace(/\{(\d)\}/g, (_, i) => String(args[Number(i)]));
  };

  /** What the user chose; kept while the document changes. */
  const state = {
    model: null,
    row: 0,
    scenarioRows: new Map(), // scenario name → row
    show: "both", // both: name and value of a parameter; values; names
    open: new Set(), // expanded concepts, by step path
    shut: new Set(), // special parameters whose content is folded, by step path
    concepts: false,
    opened: new Set(), // tables showing every row; the others show the chosen row only
    filters: new Map(), // data panel → filter text
    widths: new Map(), // table and column → the width the user gave it, in px
    message: "",
  };

  const h = (tag, props, ...children) => {
    const el = document.createElement(tag);
    for (const [key, value] of Object.entries(props ?? {})) {
      if (value == null || value === false) continue;
      if (key === "class") el.className = value;
      else if (key.startsWith("on")) el.addEventListener(key.slice(2), value);
      else if (key === "dataset") Object.assign(el.dataset, value);
      else if (key in el && key !== "list") el[key] = value;
      else el.setAttribute(key, value);
    }
    for (const child of children.flat(Infinity)) {
      if (child == null || child === false) continue;
      // Shown with one character for each letter: accents kept as separate marks ("ê" + "́",
      // as macOS types them) are drawn beside the letter by the fonts of the IDE.
      el.append(child.nodeType ? child : document.createTextNode(String(child).normalize("NFC")));
    }
    return el;
  };

  /** What the user did here; the plugin is told which specification it is about. */
  const send = (message) => {
    const path = state.model?.path;
    if (message.op !== "load" && message.file == null && path) message.file = path;
    api?.postMessage(JSON.stringify(message));
  };
  const open = (line, file) => send({ op: "open", line, file });

  // ---------------------------------------------------------------- loading

  const session = Math.floor(Math.random() * 1e9);
  let request = 0;
  // The project of the window this page is in, as the plugin names it in its answers.
  let ownWindow = null;
  let retries = 0;
  let retryTimer = 0;
  let loadTimer = 0;

  const load = () => {
    clearTimeout(retryTimer);
    request += 1;
    send({ op: "load", id: `${session}:${request}` });
  };
  /** Asks again once the user has stopped typing. */
  const loadSoon = (delay = 200) => {
    clearTimeout(loadTimer);
    loadTimer = setTimeout(load, delay);
  };

  const receive = (text) => {
    let message;
    try {
      message = JSON.parse(text);
    } catch {
      return;
    }
    // Where the user is in the code (beside it): the preview shows that scenario.
    if (message.op === "caret") {
      if (!state.model || state.model.path !== message.path || state.model.caret === message.line) return;
      state.model.caret = message.line;
      return follow();
    }
    // At once: the IDE has already gathered what was typed into one message.
    if (message.op === "changed") {
      marks.push(["changed", Date.now()]);
      return loadSoon(0);
    }
    // Sent by the plugin with the change itself: newer than any answer still on its way.
    if (message.op === "data" && message.pushed) {
      // Of another window of the IDE (a message to a view reaches it in every window):
      // not this page's. The page knows its window from the answers to its own questions.
      if (ownWindow && message.window && message.window !== ownWindow) return;
      marks.push(["changed", Date.now()]);
      clearTimeout(loadTimer);
      request += 1;
    } else if (message.op !== "data" || message.id !== `${session}:${request}`) return;
    if (!message.pushed && message.window) ownWindow = message.window;
    // Beside the code, another kind of file has the focus: what is shown stays.
    if (message.idle && state.model && !state.model.idle) return;
    if (state.model?.path !== message.path) {
      state.row = 0;
      const scroll = root.querySelector(".scroll");
      if (scroll) scroll.scrollTop = 0;
    }
    state.model = message;
    if (message.reading && retries < 40) {
      retries += 1;
      retryTimer = setTimeout(load, 1200);
    } else if (!message.reading) {
      retries = 0;
    }
    render();
    marks.push(["shown", Date.now()]);
    if (marks.length > 40) marks.splice(0, marks.length - 40);
  };
  // When the page heard of a change and when it showed the answer (the last ones): what
  // the desktop tests read to say where the time after a key goes.
  const marks = (window.gaugePreviewMarks = []);

  // ---------------------------------------------------------------- data

  const rowsOf = (data) => (data && Array.isArray(data.rows) ? data.rows : []);
  const clampRow = (data, row) => Math.max(0, Math.min(rowsOf(data).length - 1, row | 0));

  /** The value a dynamic parameter gets: from the scenario's table, else the specification's. */
  const lookup = (name, scope) => {
    for (const { data, row, id } of scope) {
      const column = data?.headers ? data.headers.indexOf(name) : -1;
      if (column < 0) continue;
      const cells = rowsOf(data)[row];
      return { known: true, value: cells ? (cells[column] ?? "") : null, id, column };
    }
    return { known: false, value: null };
  };

  /** Lights up the column a value comes from, in the table and the row card. */
  const hot = (id, column, on) => {
    for (const el of root.querySelectorAll(`[data-col="${id}:${column}"]`)) el.classList.toggle("hot", on);
  };

  const valueChip = (name, found) =>
    h(
      "span",
      {
        class: `value c${found.column % 6}${found.value === "" ? " blank" : ""}`,
        title: `<${name}>`,
        // The name is drawn by the style sheet (Both): the text of the step stays what runs.
        dataset: { col: `${found.id}:${found.column}`, k: name },
        onmouseenter: () => hot(found.id, found.column, true),
        onmouseleave: () => hot(found.id, found.column, false),
      },
      found.value === "" ? t("empty") : found.value,
    );

  const dynamic = (name, scope, bound) => {
    const found = lookup(name, scope);
    if (state.show !== "names" && found.known && found.value != null) return valueChip(name, found);
    const title = found.known ? (bound ? `<${bound}>` : null) : t("No column of the data table has this name.");
    return h("span", { class: `dynamic${found.known ? "" : " unknown"}`, title }, `<${name}>`);
  };

  /** A cell of a table: `<name>` in a step's table is a dynamic parameter. */
  const cellContent = (cell, scope, special) => {
    const inner = /^<([^<>]+)>$/.exec(cell)?.[1]?.trim();
    if (inner && special && state.model.files?.[inner]) return special(inner);
    const name = scope && inner && !inner.includes(":") ? inner : null;
    return name ? dynamic(name, scope) : cell;
  };

  /** The rows a data table's filter leaves, as indexes; `null` without a filter. */
  const matching = (data, id) => {
    const needle = (state.filters.get(id) ?? "").trim().toLowerCase();
    if (!needle) return null;
    const found = [];
    rowsOf(data).forEach((cells, index) => {
      if (cells.some((c) => String(c).toLowerCase().includes(needle))) found.push(index);
    });
    return found;
  };
  /** The row before (-1) or after (1) `row`, among the rows the filter leaves; `null` at the end. */
  const neighbour = (data, id, row, by) => {
    const kept = matching(data, id) ?? rowsOf(data).map((_, i) => i);
    const next = by < 0 ? kept.filter((i) => i < row).pop() : kept.find((i) => i > row);
    return next ?? null;
  };

  const tableEl = (data, options = {}) => {
    const { id, selected, onPick, scope, filter, special } = options;
    const rows = rowsOf(data);
    // What the widths given to the columns of this table are kept under.
    const key = options.key ?? id ?? `line:${data.line ?? data.path ?? ""}`;
    const sized = (column) => {
      const width = state.widths.get(`${key}:${column}`);
      return width ? `width:${width}px;min-width:${width}px;max-width:${width}px` : null;
    };
    const needle = (filter ?? "").trim().toLowerCase();
    const body = [];
    rows.forEach((cells, index) => {
      if (needle && !cells.some((c) => String(c).toLowerCase().includes(needle))) return;
      body.push(
        h(
          "tr",
          {
            class: index === selected ? "sel" : null,
            onclick: onPick ? () => onPick(index) : null,
            ondblclick: data.lines?.[index] != null ? () => open(data.lines[index]) : null,
          },
          h("td", { class: "idx" }, index + 1),
          (data.headers ?? []).map((_, column) =>
            h(
              "td",
              { class: onPick ? `c${column % 6}` : null, title: cells[column] ?? "", style: sized(column), dataset: id ? { col: `${id}:${column}` } : null },
              // An empty cell of a data table is said, as in the record and the steps.
              onPick && (cells[column] ?? "") === "" ? h("span", { class: "blankcell" }, t("empty")) : cellContent(cells[column] ?? "", scope, special),
            ),
          ),
        ),
      );
    });
    const wrap = h(
      "div",
      { class: `tablewrap${options.tall ? " tall" : onPick ? " five" : ""}`, onscroll: (e) => edges(e.target.parentElement) },
      h(
        "table",
        { class: onPick ? "pick" : null },
        h(
          "thead",
          null,
          h(
            "tr",
            null,
            h("th", { class: "idx" }, "#"),
            (data.headers ?? []).map((name, column) =>
              h("th", { class: onPick ? `c${column % 6}` : null, style: sized(column), dataset: id ? { col: `${id}:${column}` } : null }, name, grip(key, column)),
            ),
          ),
        ),
        h("tbody", null, body),
      ),
      needle && !body.length ? h("div", { class: "more" }, t("No row matches the filter.")) : null,
    );
    // Columns out of sight are announced on the edge they are behind; a click goes there.
    const edge = (side, by) =>
      h("button", { class: `edge ${side}`, tabIndex: -1, title: t("More columns"), onclick: () => wrap.scrollBy({ left: by * wrap.clientWidth * 0.7, behavior: "smooth" }) }, side === "right" ? "›" : "‹");
    return h("div", { class: "tablebox" }, wrap, edge("left", -1), edge("right", 1));
  };

  /**
   * The right edge of a column heading: dragged, it gives the column a width; a double click
   * gives the column back the width of its content.
   */
  const grip = (key, column) => {
    const cells = (th) => [...th.closest("table").querySelectorAll(`tr > :nth-child(${th.cellIndex + 1})`)];
    const set = (th, width) => {
      for (const cell of cells(th)) cell.style.cssText = width ? `width:${width}px;min-width:${width}px;max-width:${width}px` : "";
      edges(th.closest(".tablebox"));
    };
    return h("span", {
      class: "grip",
      title: t("Drag to resize the column; double-click to fit its content"),
      onclick: (e) => e.stopPropagation(),
      ondblclick: (e) => {
        e.stopPropagation();
        state.widths.delete(`${key}:${column}`);
        set(e.target.parentElement, null);
      },
      onpointerdown: (e) => {
        if (e.button !== 0) return;
        e.preventDefault();
        e.stopPropagation();
        const grip = e.target;
        const th = grip.parentElement;
        const from = e.clientX;
        const start = th.getBoundingClientRect().width;
        grip.setPointerCapture(e.pointerId);
        grip.classList.add("on");
        const move = (m) => {
          const width = Math.max(32, Math.round(start + m.clientX - from));
          state.widths.set(`${key}:${column}`, width);
          set(th, width);
        };
        const up = () => {
          grip.classList.remove("on");
          grip.removeEventListener("pointermove", move);
          grip.removeEventListener("pointerup", up);
          grip.removeEventListener("pointercancel", up);
        };
        grip.addEventListener("pointermove", move);
        grip.addEventListener("pointerup", up);
        grip.addEventListener("pointercancel", up);
      },
    });
  };

  /**
   * A table to choose a row from shows five rows at most, the others by scrolling: it sits
   * above the steps, which must stay in view. The chosen row is brought into view.
   */
  const fiveRows = (wrap) => {
    const body = [...wrap.querySelectorAll("tbody tr")];
    if (body.length > 5) {
      const head = wrap.querySelector("thead").getBoundingClientRect().height;
      const five = body[4].getBoundingClientRect().bottom - body[0].getBoundingClientRect().top;
      wrap.style.maxHeight = `${Math.ceil(head + five)}px`;
    }
    const chosen = wrap.querySelector("tr.sel");
    if (chosen) {
      const head = wrap.querySelector("thead").offsetHeight;
      if (chosen.offsetTop - head < wrap.scrollTop) wrap.scrollTop = chosen.offsetTop - head;
      else if (chosen.offsetTop + chosen.offsetHeight > wrap.scrollTop + wrap.clientHeight) wrap.scrollTop = chosen.offsetTop + chosen.offsetHeight - wrap.clientHeight;
    }
  };

  /** Marks the sides of a table that have columns out of sight. */
  const edges = (box) => {
    const wrap = box.querySelector(".tablewrap");
    box.classList.toggle("more-left", wrap.scrollLeft > 2);
    box.classList.toggle("more-right", wrap.scrollLeft + wrap.clientWidth < wrap.scrollWidth - 2);
  };

  const truncated = (data) =>
    data.total > rowsOf(data).length
      ? h("div", { class: "more" }, t("Showing the first {0} of {1} rows.", rowsOf(data).length, data.total))
      : null;

  const count = (data) => `${data.total ?? rowsOf(data).length} ${t("rows")} × ${(data.headers ?? []).length} ${t("columns")}`;

  /** ‹ Row n / N › — chevrons, so that nothing here looks like the green "run" triangle. */
  const rowNav = (data, row, setRow, id) => {
    const rows = rowsOf(data);
    const go = (to) => setRow(clampRow(data, to));
    const [before, after] = [neighbour(data, id, row, -1), neighbour(data, id, row, 1)];
    const kept = matching(data, id);
    return h(
      "span",
      { class: "nav" },
      h("button", { class: "btn step", title: t("Previous row (←)"), disabled: before == null, onclick: () => go(before) }, "‹"),
      h("label", { class: "at" },
        h("span", { class: "of" }, t("Row")),
        h("input", {
          type: "number", min: 1, max: rows.length, value: row + 1,
          title: t("Type a row number, Enter"),
          onfocus: (e) => e.target.select(),
          onchange: (e) => go(Number(e.target.value) - 1),
        }),
        h("span", { class: "of" }, `/ ${rows.length}`),
      ),
      h("button", { class: "btn step", title: t("Next row (→)"), disabled: after == null, onclick: () => go(after) }, "›"),
      // With a filter the arrows go through the rows it leaves; say so where the arrows are.
      kept ? h("span", { class: "filtered", title: t("The arrows go through the rows that match the filter.") }, t("filter: {0}", kept.length)) : null,
    );
  };

  /** The chosen row as a record: every column with its value, wrapping instead of cut off. */
  const record = (data, row, id) => {
    const cells = rowsOf(data)[row] ?? [];
    return h(
      "div",
      { class: "record summary" },
      (data.headers ?? []).map((name, column) =>
        h(
          "span",
          { class: `pair c${column % 6}`, dataset: { col: `${id}:${column}` } },
          h("span", { class: "k" }, name),
          cells[column] === "" || cells[column] == null
            ? h("span", { class: "v blank" }, t("empty"))
            : h("span", { class: "v" }, cells[column]),
        ),
      ),
    );
  };

  // One table is shown one way at a time: as the chosen row (a record), or as all its rows
  // (the table, where a click chooses). Never both: the same values twice read as two things.

  const sourceEl = (data) =>
    data.kind === "csv"
      ? h("span", { class: "src", title: t("Open the file"), onclick: () => open(0, data.file) }, `table: ${data.path}`)
      : h("span", { class: "src", title: t("Go to line {0}", data.line + 1), onclick: () => open(data.line) }, t("inline table"));

  const filterEl = (id) =>
    h("input", {
      class: "filter",
      type: "search",
      placeholder: t("Filter rows…"),
      value: state.filters.get(id) ?? "",
      dataset: { filter: id },
      oninput: (e) => {
        state.filters.set(id, e.target.value);
        const at = e.target.selectionStart;
        render();
        // Drawn again so that the arrows and the count follow: typing goes on.
        const again = root.querySelector(`input[data-filter="${id}"]`);
        again?.focus();
        again?.setSelectionRange(at, at);
      },
    });

  const toggleEl = (id, closed) =>
    h(
      "button",
      {
        class: "btn toggle",
        title: closed ? t("Show every row of the table, to choose one") : t("Show only the chosen row"),
        onclick: () => {
          closed ? state.opened.add(id) : state.opened.delete(id);
          render();
        },
      },
      closed ? `▸ ${t("All rows")}` : `▾ ${t("Chosen row only")}`,
    );

  const outsideEl = (data, id, row, setRow) => {
    const kept = matching(data, id);
    return kept && kept.length && !kept.includes(row)
      ? h(
          "div",
          { class: "more outside" },
          t("Row {0}, which the steps show, does not match the filter.", row + 1),
          " ",
          h("button", { class: "btnlink", onclick: () => setRow(kept[0]) }, t("Go to row {0}", kept[0] + 1)),
        )
      : null;
  };

  /** The data of the specification: it stays in view while the steps scroll. */
  const rowBar = (data, row, setRow, runRow) => {
    const id = "spec";
    const closed = !state.opened.has(id);
    const rows = rowsOf(data);
    return h(
      "div",
      { class: `rowbar${closed ? "" : " open"}` },
      h(
        "div",
        { class: "line" },
        rowNav(data, row, setRow, id),
        sourceEl(data),
        h("span", { class: "count", title: t("The specification runs once for each row.") }, count(data)),
        // The two buttons stay together at the right, on the line they fit on.
        h(
          "span",
          { class: "ends" },
          toggleEl(id, closed),
          h("button", { class: "btn run", title: t("Run the specification on this row"), onclick: runRow }, `▶ ${t("Run row")} ${row + 1}`),
        ),
      ),
      rows.length > 5 && !closed ? h("div", { class: "line" }, filterEl(id)) : null,
      closed
        ? record(data, row, id)
        : [
            outsideEl(data, id, row, setRow),
            tableEl(data, { id, selected: row, onPick: setRow, filter: state.filters.get(id) }),
            truncated(data),
          ],
    );
  };

  /** A table that the steps cannot be filled with yet: it has no rows, or could not be read. */
  const brokenData = (data, label) =>
    h(
      "div",
      { class: "data closed" },
      h("div", { class: "datahead" }, h("span", { class: "what" }, label), sourceEl(data)),
      data.error
        ? h("div", { class: "more", style: "color: var(--danger)" }, data.error)
        : h("div", { class: "more" }, t("The table has no rows, so nothing runs on it.")),
    );

  /** The data table of a scenario, with the row to fill its steps with. */
  const dataPanel = (data, { id, label, row, setRow, hint }) => {
    const rows = rowsOf(data);
    if (data.error || !rows.length) return brokenData(data, label);
    const closed = !state.opened.has(id);
    return h(
      "div",
      { class: `data${closed ? " closed" : ""}` },
      h(
        "div",
        { class: "datahead" },
        h("span", { class: "what" }, label),
        sourceEl(data),
        h("span", { class: "count", title: hint }, count(data)),
        h("span", { class: "spacer" }),
        rows.length > 5 && !closed ? filterEl(id) : null,
        rowNav(data, row, setRow, id),
        toggleEl(id, closed),
      ),
      closed
        ? record(data, row, id)
        : [
            outsideEl(data, id, row, setRow),
            tableEl(data, { id, selected: row, onPick: setRow, filter: state.filters.get(id) }),
            truncated(data),
          ],
    );
  };

  // ---------------------------------------------------------------- steps

  /** What a special parameter names: a table of a CSV file, or the text of a file. */
  const specialPanel = (value) => {
    const entry = state.model.files?.[value];
    if (!entry) return null;
    const head = h(
      "div",
      { class: "datahead" },
      h("span", { class: "what" }, entry.kind === "table" ? "table" : entry.kind === "file" ? "file" : entry.kind),
      h(
        "span",
        { class: "src", title: t("Open the file"), onclick: entry.file ? () => open(0, entry.file) : null },
        entry.path,
      ),
      entry.error
        ? null
        : h("span", { class: "count" }, entry.kind === "table" ? count(entry) : `${entry.lines} ${t("lines")}`),
    );
    let body;
    if (entry.error) body = h("div", { class: "more", style: "color: var(--danger)" }, entry.error);
    else if (entry.kind === "table") body = [tableEl(entry, { tall: true, key: `file:${value}` }), truncated(entry)];
    else
      body = [
        h("pre", { class: "file" }, entry.text),
        entry.size > 65536
          ? h("div", { class: "more" }, t("Showing the beginning of the file."))
          : null,
      ];
    return h("div", { class: "data" }, head, body);
  };

  const toggle = (key) => {
    state.open.has(key) ? state.open.delete(key) : state.open.add(key);
    render();
  };

  const stepEl = (step, scope, path) => {
    const conceptKey = `${path}:c`;
    const steps = step.concept?.steps;
    // Every concept is open or closed with the bar's switch; one click flips a single one.
    const expanded = Boolean(steps) && state.concepts !== state.open.has(conceptKey);
    const under = [];
    // What a `<table:…>` or `<file:…>` names is shown under the step; a click on it folds it.
    const specialChip = (value, key) => {
      const entry = state.model.files?.[value];
      const shown = !state.shut.has(key);
      if (shown) under.push(specialPanel(value));
      return h(
        "button",
        {
          class: `special${entry?.error ? " bad" : ""}${shown ? " on" : ""}`,
          title: entry?.error ?? `${shown ? t("Hide the content") : t("Show the content")}${entry?.file ? ` · ${t("Ctrl/Cmd+click: open the file")}` : ""}`,
          onclick: (e) => {
            // As in the code editor: with the navigation key held, a click goes to the file.
            if ((e.ctrlKey || e.metaKey) && entry?.file) return open(0, entry.file);
            shown ? state.shut.add(key) : state.shut.delete(key);
            render();
          },
        },
        `${shown ? "▾" : "▸"} <${value}>`,
      );
    };
    const text = step.parts.map((part, index) => {
      switch (part.k) {
        case "t":
          return part.v;
        case "s":
          return h("span", { class: "static", title: part.p ? `<${part.p}>` : null }, `"${part.v}"`);
        case "d":
          return dynamic(part.v, scope, part.p);
        case "x":
          return specialChip(part.v, `${path}:x${index}`);
        default:
          return h("span", { class: "dynamic" }, `<${part.v}>`);
      }
    });
    if (step.table) {
      // The table first, then what its cells name.
      const before = under.length;
      const inTable = h(
        "div",
        { class: "data" },
        tableEl(step.table, { key: `step:${path}`, scope: state.show !== "names" ? scope : null, special: (value) => specialChip(value, `${path}:t:${value}`) }),
        truncated(step.table),
      );
      under.push(inTable, ...under.splice(before));
    }
    if (step.block != null) under.push(h("pre", { class: "block" }, step.block));
    const mark = steps
      ? h("span", { class: "mark fold", onclick: () => toggle(conceptKey) }, expanded ? "▾" : "▸")
      : h("span", { class: "mark" }, "•");
    const badges = [];
    if (step.concept) {
      badges.push(
        h(
          "span",
          {
            class: "badge concept",
            title: t("Go to the concept"),
            onclick: () => open(step.concept.line, step.concept.file),
          },
          step.concept.circular ? `${t("concept")} · ${t("uses itself")}` : t("concept"),
        ),
      );
    }
    const missing = step.parts.filter((part) => part.k === "d" && !lookup(part.v, scope).known).map((part) => `<${part.v}>`);
    if (missing.length) {
      badges.push(h("span", { class: "badge warn", title: t("No column of the data table has this name.") }, `${t("no column")} ${missing.join(", ")}`));
    }
    if (step.undefined) badges.push(h("span", { class: "badge warn" }, t("not implemented")));
    if (step.library) {
      const title = t("Gauge's runner has this step; a library the project depends on implements it.");
      badges.push(h("span", { class: "badge lib", title }, t("library")));
    }
    if (step.error) badges.push(h("span", { class: "badge warn", title: step.error }, "!"));
    const target = step.impl ?? null;
    return h(
      "li",
      { class: "step" },
      h(
        "div",
        { class: "line" },
        mark,
        h("span", { class: "text" }, text),
        badges,
        // (In a narrow pane they come up over the line while the pointer is on it: kept
        // in the line, the two took a fifth of the width from the text of every step.)
        h(
          "span",
          { class: "ats" },
          target
            ? h("span", { class: "at", title: t("Go to the implementation"), onclick: () => open(target.line, target.file) }, "→ impl")
            : null,
          h(
            "span",
            { class: "at", title: t("Go to line {0}", step.line + 1), onclick: () => open(step.line, step.file) },
            `:${step.line + 1}`,
          ),
        ),
      ),
      under.length ? h("div", { class: "under" }, under) : null,
      expanded
        ? h(
            "div",
            { class: "nested" },
            h("ul", { class: "steps" }, steps.map((inner, index) => stepEl(inner, scope, `${path}/${index}`))),
          )
        : null,
    );
  };

  const stepsEl = (steps, scope, path) =>
    steps.length
      ? h("ul", { class: "steps" }, steps.map((step, index) => stepEl(step, scope, `${path}/${index}`)))
      : h("div", { class: "hint" }, t("No steps."));

  // ---------------------------------------------------------------- page

  const tagsEl = (tags) => (tags?.length ? h("div", { class: "tags" }, tags.map((tag) => h("span", { class: "tag" }, tag))) : null);

  const setRow = (row) => {
    state.row = row;
    render();
  };

  const runRows = () => {
    const data = state.model?.data;
    return rowsOf(data).length ? String(clampRow(data, state.row) + 1) : undefined;
  };

  const bar = (model) =>
    h(
      "div",
      { class: `bar${state.options ? " options" : ""}` },
      // Alone in a tab: the way back to the code. Beside the code there is nothing to switch.
      model.panel
        ? null
        : h(
            "div",
            { class: "seg mode", role: "group", "aria-label": t("Mode") },
            h("button", { class: "code", title: t("Back to the code of this specification"), onclick: () => send({ op: "code" }) }, t("Code")),
            h("button", { class: "on", "aria-pressed": "true", title: t("The preview is shown") }, t("Preview")),
          ),
      h(
        "button",
        { class: "title", title: `${model.path ?? ""}\n${t("Show in the code")}`, onclick: () => send({ op: model.panel ? "open" : "code", line: model.line }) },
        model.file ?? "Gauge",
      ),
      h("span", { class: "spacer" }),
      // In a narrow pane the two choices of how the steps read are behind one button:
      // they are set once, and took two lines above every specification.
      h(
        "button",
        {
          class: `btn viewopts${state.options ? " on" : ""}`,
          "aria-expanded": String(Boolean(state.options)),
          title: t("How the steps are shown: parameters, concepts"),
          onclick: () => ((state.options = !state.options), render()),
        },
        `${t("View")} ${state.options ? "▴" : "▾"}`,
      ),
      // What the buttons choose is said before them: "Both / Values / Parameters" alone
      // had to be tried to be understood.
      h(
        "span",
        { class: "showgroup" },
        h("span", { class: "seglabel", id: "show-label" }, t("Parameters show")),
        h(
          "span",
          { class: "seg", role: "group", "aria-labelledby": "show-label" },
          [
            ["both", "Name + value", "Show each parameter's name with the value of the chosen row"],
            ["values", "Value", "Show the values of the chosen row in the steps"],
            ["names", "Name", "Show the parameter names as written"],
          ].map(([show, label, title]) =>
            h(
              "button",
              { class: state.show === show ? "on" : null, title: t(title), dataset: { show }, onclick: () => ((state.show = show), render()) },
              t(label),
            ),
          ),
        ),
      ),
      // A box to tick: "▸ Concepts" beside the green ▶ looked like one more way to run.
      h(
        "label",
        { class: "check concepts", title: t("Show the steps inside every concept") },
        h("input", {
          type: "checkbox",
          checked: state.concepts,
          onchange: () => {
            state.concepts = !state.concepts;
            for (const key of [...state.open]) if (key.endsWith(":c")) state.open.delete(key);
            render();
          },
        }),
        t("Expand concepts"),
      ),
      // One button runs the specification, on every row when it has a data table; the button
      // beside the row runs that row alone.
      model.error
        ? null
        : h(
            "button",
            { class: "btn run spec", title: rowsOf(model.data).length ? t("Run the specification on every row") : t("Run the specification"), onclick: () => send({ op: "run" }) },
            // Said in words: three green triangles (the specification, the row, the
            // scenario) did not tell which runs what.
            `▶ ${rowsOf(model.data).length ? t("Run all rows") : t("Run specification")}`,
          ),
    );

  // The scenario the caret of the code is in: marked, and brought into sight when the
  // caret enters it (not at every move in it: the user may have scrolled on purpose).
  let followed = null;
  const follow = () => {
    const model = state.model;
    const scroll = root.querySelector(".scroll");
    if (!model?.panel || !scroll || model.caret == null) return;
    let current = null;
    for (const el of scroll.querySelectorAll(".scenario[data-line]")) {
      if (Number(el.dataset.line) <= model.caret) current = el;
      el.classList.remove("current");
    }
    if (!current) {
      followed = null;
      return;
    }
    current.classList.add("current");
    const key = `${model.path}:${current.dataset.index}`;
    if (key === followed) return;
    followed = key;
    const [top, bottom] = [current.offsetTop - scroll.offsetTop, current.offsetTop - scroll.offsetTop + current.offsetHeight];
    if (top < scroll.scrollTop || bottom > scroll.scrollTop + scroll.clientHeight) scroll.scrollTop = Math.max(0, top - 8);
  };
  // How a scenario ended in the last run that had it.
  const outcomeEl = (scenario) => {
    if (scenario.running) return h("span", { class: "outcome running", title: t("The scenario is running") }, t("Running…"));
    if (scenario.ended === true) return h("span", { class: "outcome passed", title: t("The scenario passed in its last run") }, `✓ ${t("Passed")}`);
    if (scenario.ended === false) return h("span", { class: "outcome failed", title: t("The scenario failed in its last run") }, `✕ ${t("Failed")}`);
    return null;
  };
  // What a failed scenario said: the first lines, the rest on a click.
  const failureEl = (scenario, key) => {
    if (scenario.ended !== false || scenario.running || !scenario.failure) return null;
    const lines = scenario.failure.split("\n");
    const whole = state.open.has(key) || lines.length <= 3;
    return h(
      "div",
      { class: "failure" },
      h("pre", null, (whole ? lines : lines.slice(0, 3)).join("\n")),
      lines.length > 3
        ? h("button", { class: "more", onclick: () => (toggle(key), render()) }, whole ? t("Show less") : t("Show all {0} lines", lines.length))
        : null,
    );
  };

  const render = () => {
    const model = state.model;
    if (!model) {
      root.replaceChildren(h("div", { class: "empty" }, state.message || t("Loading…")));
      return;
    }
    if (model.idle) {
      root.replaceChildren(
        h("div", { class: "empty" }, t("Open a specification (.spec): its preview is shown here and follows the file you are editing.")),
      );
      return;
    }
    const keep = root.querySelector(".scroll")?.scrollTop ?? 0;
    if (model.error) {
      root.replaceChildren(bar(model), h("div", { class: "empty" }, model.error));
      return;
    }
    state.row = clampRow(model.data, state.row);
    // The steps around every scenario, in a block of their own: not a scenario (no run button, a
    // dashed frame), and not a part of the scenario beside it.
    const frame = (kind, title, line, steps) =>
      h(
        "div",
        { class: `section frame ${kind}` },
        h("div", { class: "fhead" }, h("h3", line == null ? null : { class: "goto", title: t("Go to line {0}", line + 1), onclick: () => open(line) }, title)),
        h("div", { class: "scbody" }, steps),
      );
    const specScope = model.data ? [{ data: model.data, row: state.row, id: "spec" }] : [];
    const content = [];
    if (model.reading) content.push(h("div", { class: "notice" }, t("Reading the Gauge project…")));
    if (model.truncated) content.push(h("div", { class: "notice" }, t("Not every step is shown: the specification is very long.")));
    content.push(
      h(
        "div",
        { class: "head" },
        h("h1", { class: "goto", title: t("Go to line {0}", model.line + 1), onclick: () => open(model.line) }, model.name ?? model.file),
        tagsEl(model.tags),
        (() => {
          const ended = model.scenarios.filter((sc) => sc.ended != null && !sc.running);
          const failed = ended.filter((sc) => sc.ended === false).length;
          const running = model.scenarios.some((sc) => sc.running);
          if (!ended.length && !running) return null;
          const words = [];
          if (failed) words.push(t("{0} failed", failed));
          if (ended.length - failed) words.push(t("{0} passed", ended.length - failed));
          const rest = model.scenarios.length - ended.length;
          if (rest && ended.length) words.push(t("{0} not run", rest));
          return h(
            "div",
            { class: `lastrun ${running ? "running" : failed ? "failed" : "passed"}` },
            running ? t("Running…") : `${t("Last run")}: ${words.join(", ")}`,
          );
        })(),
      ),
    );
    // With rows the table lives in the bar above; without, it says here why nothing runs on it.
    if (model.data && !rowsOf(model.data).length) content.push(brokenData(model.data, t("Data table")));
    if (model.contexts.length) {
      content.push(frame("setup", t("Before every scenario"), model.contexts[0].line, stepsEl(model.contexts, specScope, "ctx")));
    }
    if (!model.scenarios.length) content.push(h("div", { class: "hint" }, t("This specification has no scenarios yet.")));
    model.scenarios.forEach((scenario, index) => {
      const id = `sc${index}`;
      const own = scenario.data;
      const row = own ? clampRow(own, state.scenarioRows.get(scenario.name) ?? 0) : 0;
      const scope = own ? [{ data: own, row, id }, ...specScope] : specScope;
      content.push(
        h(
          "div",
          { class: `scenario${scenario.ended === false && !scenario.running ? " failed" : ""}`, dataset: { line: scenario.line, index } },
          h(
            "div",
            { class: "schead" },
            h(
              "div",
              { class: "grow" },
              h("h2", { class: "goto", title: t("Go to line {0}", scenario.line + 1), onclick: () => open(scenario.line) }, scenario.name),
              // (How it ended, under the name with the tags: beside the name it took
              // the width the name needs in a narrow pane.)
              h("div", { class: "meta" }, outcomeEl(scenario), tagsEl(scenario.tags)),
            ),
            h(
              "button",
              { class: "btn run scenario-run", title: t("Run the scenario"), onclick: () => send({ op: "run", line: scenario.line, rows: runRows() }) },
              `▶ ${t("Run")}`,
            ),
          ),
          failureEl(scenario, `${id}:f`),
          h(
            "div",
            { class: "scbody" },
            own
              ? dataPanel(own, {
                  id,
                  label: t("Scenario data table"),
                  row,
                  setRow: (to) => {
                    state.scenarioRows.set(scenario.name, to);
                    render();
                  },
                  hint: t("The scenario runs once for each row."),
                })
              : null,
            stepsEl(scenario.steps, scope, id),
          ),
        ),
      );
    });
    if (model.dashes != null) {
      // Where the tear down would be: what the line of dashes is, and what was probably meant.
      content.push(
        h(
          "div",
          { class: "notice warn goto", title: t("Go to line {0}", model.dashes + 1), onclick: () => open(model.dashes) },
          t("Line {0} is a line of dashes (---), a comment to Gauge: the steps after it are steps of the scenario above. A tear down starts with underscores (___).", model.dashes + 1),
        ),
      );
    }
    if (model.teardown.length) {
      content.push(
        frame("teardown", t("Tear down — after every scenario"), model.teardownLine ?? model.teardown[0].line, stepsEl(model.teardown, specScope, "td")),
      );
    }
    const scroll = h("div", { class: `scroll show-${state.show}`, tabIndex: -1 }, content);
    const sticky = rowsOf(model.data).length
      ? rowBar(model.data, state.row, setRow, () => send({ op: "run", rows: runRows() }))
      : null;
    root.replaceChildren(...[bar(model), sticky, scroll].filter(Boolean));
    scroll.scrollTop = keep;
    follow();
    for (const wrap of root.querySelectorAll(".tablewrap.five")) fiveRows(wrap);
    for (const box of root.querySelectorAll(".tablebox")) edges(box);
    // The chosen row stays in sight inside its table.
    for (const chosen of root.querySelectorAll("tr.sel")) {
      const wrap = chosen.closest(".tablewrap");
      const top = chosen.offsetTop - 26;
      if (top < wrap.scrollTop || top + chosen.offsetHeight > wrap.scrollTop + wrap.clientHeight - 26) {
        wrap.scrollTop = Math.max(0, top - wrap.clientHeight / 2 + 26);
      }
    }
  };

  // The arrow keys go through the rows of the specification's table.
  window.addEventListener("keydown", (e) => {
    if (e.metaKey || e.ctrlKey || e.altKey || /^(INPUT|TEXTAREA|SELECT)$/.test(e.target.tagName)) return;
    const data = state.model?.data;
    if (!rowsOf(data).length) return;
    const kept = matching(data, "spec") ?? rowsOf(data).map((_, i) => i);
    const to = {
      ArrowLeft: neighbour(data, "spec", state.row, -1),
      ArrowRight: neighbour(data, "spec", state.row, 1),
      Home: kept[0],
      End: kept[kept.length - 1],
    }[e.key];
    if (to == null || clampRow(data, to) === state.row) return;
    e.preventDefault();
    setRow(clampRow(data, to));
  });

  window.addEventListener("resize", () => root.querySelectorAll(".tablebox").forEach(edges));
  render();
  if (!api) {
    state.message = "This page is shown inside OpenIDEA.";
    render();
    return;
  }
  api.onMessage(receive);
  api.document?.onChange?.(() => loadSoon());
  load();
  // The page may be ready before the plugin is: ask once more if nothing came.
  setTimeout(() => state.model || load(), 1500);
})();
