// The preview of a Gauge specification: its scenarios and steps as they run, filled with
// the row of the data table the user picks. The plugin's code sends what to show
// (src/preview.rs); this page only asks for it and draws it.
(() => {
  "use strict";

  const api = window.openidea;
  const root = document.getElementById("root");

  const VI = {
    "Values": "Giá trị",
    "Both": "Cả hai",
    "Show each parameter's name with the value of the chosen row": "Hiện tên tham số kèm giá trị của dòng đang chọn",
    "Mode": "Chế độ",
    "Code": "Code",
    "Preview": "Preview",
    "Back to the code of this specification": "Quay lại code của specification này",
    "The preview is shown": "Đang xem preview",
    "Show in the code": "Hiện trong code",
    "Open a specification (.spec): its preview is shown here and follows the file you are editing.":
      "Hãy mở một specification (.spec): preview hiển thị ở đây và đi theo file bạn đang sửa.",
    "Parameters": "Tham số",
    "Show the values of the chosen row in the steps": "Hiển thị giá trị của dòng đang chọn trong step",
    "Show the parameter names as written": "Hiển thị tên tham số như trong file",
    "Concepts": "Concept",
    "Expand or collapse every concept": "Mở hoặc thu gọn mọi concept",
    "Run": "Chạy",
    "Run the specification": "Chạy specification",
    "Run the specification on this row": "Chạy specification với dòng này",
    "Run the scenario": "Chạy scenario",
    "Run row": "Chạy dòng",
    "All rows": "Tất cả",
    "Run the specification on every row": "Chạy specification với mọi dòng dữ liệu",
    "Reading the Gauge project…": "Đang đọc dự án Gauge…",
    "Loading…": "Đang tải…",
    "Data table": "Bảng dữ liệu",
    "Scenario data table": "Bảng dữ liệu của scenario",
    "rows": "dòng",
    "columns": "cột",
    "Row": "Dòng",
    "of": "trên",
    "Type a row number, Enter": "Gõ số dòng rồi Enter",
    "Previous row (←)": "Dòng trước (←)",
    "Next row (→)": "Dòng sau (→)",
    "Hide the table": "Ẩn bảng",
    "Show the table": "Hiện bảng",
    "Filter rows…": "Lọc dòng…",
    "More columns": "Còn cột khác",
    "filter: {0}": "lọc: {0} dòng",
    "The arrows go through the rows that match the filter.": "Mũi tên đi qua các dòng khớp bộ lọc.",
    "Row {0}, which the steps show, does not match the filter.": "Dòng {0} (đang hiện trong step) không khớp bộ lọc.",
    "Go to row {0}": "Tới dòng {0}",
    "Open the file": "Mở file",
    "The table has no rows, so nothing runs on it.": "Bảng không có dòng nào nên không có gì để chạy.",
    "No row matches the filter.": "Không có dòng nào khớp bộ lọc.",
    "Showing the first {0} of {1} rows.": "Đang hiển thị {0} dòng đầu trên tổng {1} dòng.",
    "Before every scenario": "Trước mỗi scenario",
    "Tear down — after every scenario": "Tear down — sau mỗi scenario",
    "No steps.": "Chưa có step.",
    "This specification has no scenarios yet.": "Specification này chưa có scenario.",
    "concept": "concept",
    "not implemented": "chưa có implementation",
    "uses itself": "tự gọi chính nó",
    "Go to line {0}": "Tới dòng {0}",
    "Go to the concept": "Tới concept",
    "Go to the implementation": "Tới implementation",
    "No column of the data table has this name.": "Không có cột nào của bảng dữ liệu mang tên này.",
    "empty": "rỗng",
    "lines": "dòng",
    "Showing the beginning of the file.": "Đang hiển thị phần đầu của file.",
    "The specification runs once for each row.": "Specification chạy một lần cho mỗi dòng.",
    "The scenario runs once for each row.": "Scenario chạy một lần cho mỗi dòng.",
    "Not every step is shown: the specification is very long.": "Không hiển thị hết các step: specification quá dài.",
    "inline table": "bảng trong file",
    "Hide the content": "Ẩn nội dung",
    "Show the content": "Hiện nội dung",
    "no column": "không có cột",
    "text": "văn bản",
  };
  let lang = "en";
  const t = (text, ...args) => {
    const found = lang.toLowerCase().startsWith("vi") ? VI[text] : null;
    return (found ?? text).replace(/\{(\d)\}/g, (_, i) => String(args[Number(i)]));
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
    closed: new Set(), // data panels whose table is hidden
    filters: new Map(), // data panel → filter text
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
      el.append(child.nodeType ? child : document.createTextNode(String(child)));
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
    if (message.op === "changed") return loadSoon(300);
    if (message.op !== "data" || message.id !== `${session}:${request}`) return;
    lang = typeof message.lang === "string" ? message.lang : lang;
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
  };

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
              { class: onPick ? `c${column % 6}` : null, title: cells[column] ?? "", dataset: id ? { col: `${id}:${column}` } : null },
              // An empty cell of a data table is said, as in the record and the steps.
              onPick && (cells[column] ?? "") === "" ? h("span", { class: "blankcell" }, t("empty")) : cellContent(cells[column] ?? "", scope, special),
            ),
          ),
        ),
      );
    });
    const wrap = h(
      "div",
      { class: `tablewrap${options.tall ? " tall" : ""}`, onscroll: (e) => edges(e.target.parentElement) },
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
              h("th", { class: onPick ? `c${column % 6}` : null, dataset: id ? { col: `${id}:${column}` } : null }, name),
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

  /** The row the steps are filled with: it stays in view while the steps scroll. */
  const rowBar = (data, row, setRow, runRow, runAll) =>
    h(
      "div",
      { class: "rowbar" },
      h(
        "div",
        { class: "line" },
        rowNav(data, row, setRow, "spec"),
        h("span", { class: "spacer" }),
        h("button", { class: "btn run", title: t("Run the specification on this row"), onclick: runRow }, `▶ ${t("Row")} ${row + 1}`),
        h("button", { class: "btn run all", title: t("Run the specification on every row"), onclick: runAll }, `▶ ${t("All rows")}`),
      ),
      record(data, row, "spec"),
    );

  /** The data table of the specification or of a scenario, with the row to fill the steps with. */
  const dataPanel = (data, { id, label, row, setRow, hint, local }) => {
    const rows = rowsOf(data);
    const closed = state.closed.has(id);
    const source =
      data.kind === "csv"
        ? h("span", { class: "src", title: t("Open the file"), onclick: () => open(0, data.file) }, `table: ${data.path}`)
        : h("span", { class: "src", title: t("Go to line {0}", data.line + 1), onclick: () => open(data.line) }, t("inline table"));
    const head = h(
      "div",
      { class: "datahead" },
      h("span", { class: "what" }, label),
      source,
      data.error ? null : h("span", { class: "count", title: hint }, count(data)),
      h("span", { class: "spacer" }),
      rows.length > 8 && !closed
        ? h("input", {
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
          })
        : null,
      local && rows.length ? rowNav(data, row, setRow, id) : null,
      h(
        "button",
        {
          class: "btn toggle",
          title: closed ? t("Show the table") : t("Hide the table"),
          onclick: () => {
            closed ? state.closed.delete(id) : state.closed.add(id);
            render();
          },
        },
        closed ? `▸ ${t("Show the table")}` : `▾ ${t("Hide the table")}`,
      ),
    );
    const table = () => tableEl(data, { id, selected: row, onPick: setRow, filter: state.filters.get(id) });
    const kept = matching(data, id);
    const outside =
      kept && kept.length && !kept.includes(row) && !closed
        ? h(
            "div",
            { class: "more outside" },
            t("Row {0}, which the steps show, does not match the filter.", row + 1),
            " ",
            h("button", { class: "btnlink", onclick: () => setRow(kept[0]) }, t("Go to row {0}", kept[0] + 1)),
          )
        : null;
    return h(
      "div",
      { class: `data${closed ? " closed" : ""}` },
      head,
      outside,
      data.error ? h("div", { class: "more", style: "color: var(--danger)" }, data.error) : null,
      !data.error && !rows.length ? h("div", { class: "more" }, t("The table has no rows, so nothing runs on it.")) : null,
      // A scenario's table that is hidden still says which row its steps are filled with.
      local && rows.length && closed ? record(data, row, id) : null,
      closed || data.error || !rows.length ? null : [table(), truncated(data)],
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
    else if (entry.kind === "table") body = [tableEl(entry, { tall: true }), truncated(entry)];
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
          title: entry?.error ?? (shown ? t("Hide the content") : t("Show the content")),
          onclick: () => {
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
        tableEl(step.table, { scope: state.show !== "names" ? scope : null, special: (value) => specialChip(value, `${path}:t:${value}`) }),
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
        target
          ? h("span", { class: "at", title: t("Go to the implementation"), onclick: () => open(target.line, target.file) }, "→ impl")
          : null,
        h(
          "span",
          { class: "at", title: t("Go to line {0}", step.line + 1), onclick: () => open(step.line, step.file) },
          `:${step.line + 1}`,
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
      { class: "bar" },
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
      h(
        "span",
        { class: "seg" },
        [
          ["both", "Both", "Show each parameter's name with the value of the chosen row"],
          ["values", "Values", "Show the values of the chosen row in the steps"],
          ["names", "Parameters", "Show the parameter names as written"],
        ].map(([show, label, title]) =>
          h(
            "button",
            { class: state.show === show ? "on" : null, title: t(title), dataset: { show }, onclick: () => ((state.show = show), render()) },
            t(label),
          ),
        ),
      ),
      h(
        "button",
        {
          class: "btn",
          title: t("Expand or collapse every concept"),
          onclick: () => {
            state.concepts = !state.concepts;
            for (const key of [...state.open]) if (key.endsWith(":c")) state.open.delete(key);
            render();
          },
        },
        `${state.concepts ? "▾" : "▸"} ${t("Concepts")}`,
      ),
      // With a data table the run buttons are beside the row: this row, or all of them.
      model.error || rowsOf(model.data).length
        ? null
        : h("button", { class: "btn run icon", title: t("Run the specification"), onclick: () => send({ op: "run" }) }, "▶"),
    );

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
      ),
    );
    if (model.data) {
      content.push(
        dataPanel(model.data, {
          id: "spec",
          label: t("Data table"),
          row: state.row,
          setRow,
          hint: t("The specification runs once for each row."),
        }),
      );
    }
    if (model.contexts.length) {
      content.push(h("div", { class: "section" }, h("h3", null, t("Before every scenario")), stepsEl(model.contexts, specScope, "ctx")));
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
          { class: "scenario" },
          h(
            "div",
            { class: "schead" },
            h(
              "div",
              { class: "grow" },
              h("h2", { class: "goto", title: t("Go to line {0}", scenario.line + 1), onclick: () => open(scenario.line) }, scenario.name),
              tagsEl(scenario.tags),
            ),
            h(
              "button",
              { class: "btn run icon", title: t("Run the scenario"), onclick: () => send({ op: "run", line: scenario.line, rows: runRows() }) },
              "▶",
            ),
          ),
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
                  local: true,
                })
              : null,
            stepsEl(scenario.steps, scope, id),
          ),
        ),
      );
    });
    if (model.teardown.length) {
      content.push(
        h("div", { class: "section" }, h("h3", null, t("Tear down — after every scenario")), stepsEl(model.teardown, specScope, "td")),
      );
    }
    const scroll = h("div", { class: `scroll show-${state.show}`, tabIndex: -1 }, content);
    const sticky = rowsOf(model.data).length
      ? rowBar(model.data, state.row, setRow, () => send({ op: "run", rows: runRows() }), () => send({ op: "run" }))
      : null;
    root.replaceChildren(...[bar(model), sticky, scroll].filter(Boolean));
    scroll.scrollTop = keep;
    for (const box of scroll.querySelectorAll(".tablebox")) edges(box);
    // The chosen row stays in sight inside its table.
    for (const chosen of scroll.querySelectorAll("tr.sel")) {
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
