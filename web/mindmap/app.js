// The mind map of a Gauge project: the specifications around the project, their scenarios
// around them. Filtered by tag and by name. The plugin's code sends the specifications
// (src/plugin.rs); this page lays them out and draws them.
(() => {
  "use strict";

  const api = window.openidea;
  const root = document.getElementById("root");
  const SVG = "http://www.w3.org/2000/svg";

  const t = (text, ...args) => {
    return text.replace(/\{(\d)\}/g, (_, i) => String(args[Number(i)]));
  };

  const state = {
    model: null,
    query: "",
    tags: new Set(),
    all: false, // every chosen tag, not any of them
    tagQuery: "",
    showTags: true,
    look: "ide", // the theme of the map: the IDE's colours, or one of LOOKS
    folded: new Map(), // specification file → folded by the user
    selected: null, // node id
    view: { x: 0, y: 0, k: 1 },
    moved: false, // the user placed the map: keep it there
  };

  /** The themes of the map. "ide" follows the IDE; the others bring their own colours. */
  const LOOKS = [
    ["ide", "IDE theme", "The colours of the IDE's theme"],
    ["branches", "Colour per specification", "Each specification and its scenarios in a colour of their own"],
    ["paper", "Paper", "Light and warm, the same in a light and in a dark IDE"],
    ["night", "Night", "Dark blue, the same in a light and in a dark IDE"],
    ["outline", "Outline", "Black on white, for printing"],
  ];

  const h = (tag, props, ...children) => {
    const el = document.createElement(tag);
    for (const [key, value] of Object.entries(props ?? {})) {
      if (value == null || value === false) continue;
      if (key === "class") el.className = value;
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
  const s = (tag, attrs, ...children) => {
    const el = document.createElementNS(SVG, tag);
    for (const [key, value] of Object.entries(attrs ?? {})) {
      if (value == null || value === false) continue;
      if (key.startsWith("on")) el.addEventListener(key.slice(2), value);
      else el.setAttribute(key, value);
    }
    for (const child of children.flat(Infinity)) {
      if (child == null || child === false) continue;
      el.append(child.nodeType ? child : document.createTextNode(String(child)));
    }
    return el;
  };

  const send = (message) => api?.postMessage(JSON.stringify(message));

  /** For matching names whatever their case and accents ("dang nhap" finds "Đăng nhập"). */
  const fold = (text) =>
    String(text ?? "")
      .normalize("NFD")
      .replace(/[̀-ͯ]/g, "")
      .replace(/[đĐ]/g, "d")
      .toLowerCase();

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
  const loadSoon = () => {
    clearTimeout(loadTimer);
    loadTimer = setTimeout(load, 400);
  };

  const receive = (text) => {
    let message;
    try {
      message = JSON.parse(text);
    } catch {
      return;
    }
    if (message.op === "changed") return loadSoon();
    if (message.op !== "data" || message.id !== `${session}:${request}`) return;
    const first = !state.model?.projects;
    // The theme chosen before, kept by the plugin: a page has no storage of its own.
    if (first && LOOKS.some(([id]) => id === message.look)) state.look = message.look;
    state.model = message;
    if (message.reading && retries < 40) {
      retries += 1;
      retryTimer = setTimeout(load, 1200);
    } else if (!message.reading) {
      retries = 0;
    }
    if (first) state.moved = false;
    render();
  };

  // ---------------------------------------------------------------- filter

  const projects = () => state.model?.projects ?? [];

  /** Every tag with the number of scenarios it is on (a specification's tags are on all of its scenarios). */
  const allTags = () => {
    const counts = new Map();
    for (const project of projects()) {
      for (const spec of project.specs) {
        const scenarios = spec.scenarios.length ? spec.scenarios : [{ tags: [] }];
        for (const scenario of scenarios) {
          for (const tag of new Set([...spec.tags, ...scenario.tags])) counts.set(tag, (counts.get(tag) ?? 0) + 1);
        }
      }
    }
    return [...counts].sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]));
  };

  const tagsMatch = (tags) => {
    if (!state.tags.size) return true;
    const has = (tag) => tags.includes(tag);
    return state.all ? [...state.tags].every(has) : [...state.tags].some(has);
  };

  /** The specifications and scenarios the filter leaves, with the totals. */
  const filtered = () => {
    const needle = fold(state.query.trim());
    const totals = { specs: 0, scenarios: 0, shownSpecs: 0, shownScenarios: 0 };
    const out = projects().map((project) => {
      const specs = [];
      for (const spec of project.specs) {
        totals.specs += 1;
        totals.scenarios += spec.scenarios.length;
        const named = !needle || fold(spec.name).includes(needle) || fold(spec.path).includes(needle);
        const scenarios = spec.scenarios.filter(
          (scenario) => tagsMatch([...spec.tags, ...scenario.tags]) && (named || fold(scenario.name).includes(needle)),
        );
        const shown = spec.scenarios.length ? scenarios.length > 0 : named && tagsMatch(spec.tags);
        if (!shown) continue;
        totals.shownSpecs += 1;
        totals.shownScenarios += scenarios.length;
        specs.push({ spec, scenarios });
      }
      return { project, specs };
    });
    return { projects: out.filter((p) => p.specs.length), totals, needle };
  };

  // ---------------------------------------------------------------- layout

  const SIZES = {
    root: { h: 38, pad: 16, font: 14, weight: 600, max: 240 },
    spec: { h: 30, pad: 12, font: 13, weight: 600, max: 320 },
    scenario: { h: 24, pad: 10, font: 12, weight: 400, max: 380 },
  };
  const GAP = { rootSpec: 72, specScenario: 52, rows: 6, blocks: 14, projects: 70 };

  const canvas = document.createElement("canvas").getContext("2d");
  const family = () => getComputedStyle(document.body).fontFamily || "sans-serif";
  const measure = (text, size) => {
    canvas.font = `${size.weight} ${size.font}px ${family()}`;
    return canvas.measureText(text).width;
  };
  /** `text` cut to `width` pixels. */
  const cut = (text, size, width) => {
    if (measure(text, size) <= width) return text;
    let low = 0;
    let high = text.length;
    while (low < high) {
      const mid = (low + high + 1) >> 1;
      if (measure(`${text.slice(0, mid)}…`, size) <= width) low = mid;
      else high = mid - 1;
    }
    return `${text.slice(0, low).trimEnd()}…`;
  };

  const label = (kind, name, tags) => {
    const size = SIZES[kind];
    const text = cut(name || "—", size, size.max);
    let width = measure(text, size);
    let shownTags = "";
    if (state.showTags && tags?.length) {
      shownTags = cut(tags.map((tag) => `#${tag}`).join(" "), { ...size, weight: 400, font: size.font - 1 }, 180);
      width += 8 + measure(shownTags, { ...size, weight: 400, font: size.font - 1 });
    }
    return { text, tagText: shownTags, w: Math.ceil(width) + size.pad * 2, h: size.h };
  };

  /** Places the nodes from left to right: the project, its specifications, their scenarios. */
  const layout = (shown, filtering) => {
    const nodes = [];
    const links = [];
    const many = shown.totals.shownScenarios > 250;
    let top = 0;
    for (const { project, specs } of shown.projects) {
      const blocks = specs.map(({ spec, scenarios }) => {
        const chosen = state.folded.get(spec.file);
        const folded = scenarios.length > 0 && (chosen ?? (many && !filtering));
        const rows = folded ? [] : scenarios.map((scenario) => ({ scenario, box: label("scenario", scenario.name, scenario.tags) }));
        const inner = rows.reduce((sum, row) => sum + row.box.h, 0) + Math.max(0, rows.length - 1) * GAP.rows;
        return { spec, scenarios, folded, rows, box: label("spec", spec.name, spec.tags), height: Math.max(SIZES.spec.h, inner) };
      });
      // One direction, left to right: the project, its specifications below one another in
      // the order of the files, their scenarios to the right. Read like a tree, top to bottom.
      const sides = [blocks];
      const heights = sides.map((side) => side.reduce((sum, block) => sum + block.height, 0) + Math.max(0, side.length - 1) * GAP.blocks);
      const tall = Math.max(SIZES.root.h, ...heights);
      const rootBox = label("root", project.name);
      const rootId = `root:${project.root}`;
      const cy = top + tall / 2;
      nodes.push({ id: rootId, kind: "root", x: -rootBox.w / 2, y: cy - rootBox.h / 2, ...rootBox, name: project.name, detail: project.root, file: `${project.root}/manifest.json`, tags: [] });
      sides.forEach((side, index) => {
        const dir = index === 0 ? 1 : -1;
        let y = cy - heights[index] / 2;
        let branch = -1;
        for (const block of side) {
          branch = (branch + 1) % 8;
          const { spec, box } = block;
          const specX = dir > 0 ? rootBox.w / 2 + GAP.rootSpec : -rootBox.w / 2 - GAP.rootSpec - box.w;
          const specY = y + block.height / 2 - box.h / 2;
          const specId = `spec:${spec.file}`;
          nodes.push({
            id: specId, kind: "spec", branch, x: specX, y: specY, ...box, dir, name: spec.name, detail: spec.path, file: spec.file, line: spec.line,
            tags: spec.tags, count: block.scenarios.length, total: spec.scenarios.length, folded: block.folded,
          });
          links.push({ kind: "spec", branch, dir, from: [dir > 0 ? rootBox.w / 2 : -rootBox.w / 2, cy], to: [dir > 0 ? specX : specX + box.w, specY + box.h / 2] });
          const inner = block.rows.reduce((sum, row) => sum + row.box.h, 0) + Math.max(0, block.rows.length - 1) * GAP.rows;
          let rowY = y + (block.height - inner) / 2;
          // Past the fold button of the specification.
          const edge = dir > 0 ? specX + box.w + 18 : specX - 18;
          for (const { scenario, box: rowBox } of block.rows) {
            const x = dir > 0 ? edge + GAP.specScenario - 18 : edge - GAP.specScenario + 18 - rowBox.w;
            nodes.push({
              id: `scenario:${spec.file}:${scenario.line}`, kind: "scenario", branch, x, y: rowY, ...rowBox, dir, name: scenario.name,
              detail: `${spec.path}:${scenario.line + 1}`, file: spec.file, line: scenario.line, scenario: true,
              tags: [...new Set([...spec.tags, ...scenario.tags])], parent: spec.name,
            });
            links.push({ kind: "scenario", branch, dir, from: [edge, specY + box.h / 2], to: [dir > 0 ? x : x + rowBox.w, rowY + rowBox.h / 2] });
            rowY += rowBox.h + GAP.rows;
          }
          y += block.height + GAP.blocks;
        }
      });
      top += tall + GAP.projects;
    }
    const bounds = nodes.reduce(
      (b, n) => ({ x0: Math.min(b.x0, n.x - 20), y0: Math.min(b.y0, n.y), x1: Math.max(b.x1, n.x + n.w + 20), y1: Math.max(b.y1, n.y + n.h) }),
      { x0: Infinity, y0: Infinity, x1: -Infinity, y1: -Infinity },
    );
    return { nodes, links, bounds };
  };

  // ---------------------------------------------------------------- drawing

  let current = { nodes: [], links: [], bounds: null };
  let svg = null;
  let viewport = null;

  const applyView = () => {
    const { x, y, k } = state.view;
    viewport?.setAttribute("transform", `translate(${x} ${y}) scale(${k})`);
  };

  /** The smallest scale the map is shown at by itself: below it the names cannot be read. */
  const READABLE = 0.85;

  /**
   * Places the map in the view. By itself the map stays readable: one too large for the
   * view starts at the project, and is moved from there. `whole` (the Fit button) shows all of it.
   */
  const fit = (whole = false) => {
    const b = current.bounds;
    if (!svg || !b || !Number.isFinite(b.x0)) return;
    const { width, height } = svg.getBoundingClientRect();
    if (!width || !height) return;
    const pad = 16;
    const all = Math.min(1, (width - pad * 2) / (b.x1 - b.x0), (height - pad * 2) / (b.y1 - b.y0));
    const k = Math.max(whole ? 0.08 : READABLE, all);
    const rootNode = current.nodes.find((n) => n.kind === "root");
    const wide = (b.x1 - b.x0) * k > width - pad * 2;
    const tall = (b.y1 - b.y0) * k > height - pad * 2;
    state.view = {
      k,
      // The map reads from the left: one too wide starts at the project, on the left edge.
      x: wide ? pad - b.x0 * k : width / 2 - ((b.x0 + b.x1) / 2) * k,
      // A map too tall starts at its (first) project, in the middle of the view.
      y: tall ? height / 2 - (rootNode ? rootNode.y + rootNode.h / 2 : (b.y0 + b.y1) / 2) * k : height / 2 - ((b.y0 + b.y1) / 2) * k,
    };
    state.moved = false;
    applyView();
    stage?.classList.toggle("clipped", wide || tall);
  };

  /** Brings a node to the middle of the view. */
  const reveal = (node) => {
    const { width, height } = svg.getBoundingClientRect();
    state.view.x = width / 2 - (node.x + node.w / 2) * state.view.k;
    state.view.y = height / 2 - (node.y + node.h / 2) * state.view.k;
    state.moved = true;
    applyView();
  };

  const zoom = (factor, cx, cy) => {
    const rect = svg.getBoundingClientRect();
    const px = cx ?? rect.width / 2;
    const py = cy ?? rect.height / 2;
    const k = Math.max(0.08, Math.min(3, state.view.k * factor));
    const ratio = k / state.view.k;
    state.view = { k, x: px - (px - state.view.x) * ratio, y: py - (py - state.view.y) * ratio };
    state.moved = true;
    applyView();
  };

  const curve = ({ from, to }) => {
    const mid = (from[0] + to[0]) / 2;
    return `M${from[0]} ${from[1]} C${mid} ${from[1]} ${mid} ${to[1]} ${to[0]} ${to[1]}`;
  };

  /** The name with the part that matches the search set apart. */
  const nameSpans = (text, needle) => {
    const at = needle ? fold(text).indexOf(needle) : -1;
    // Folding keeps one character for one character, but for a few (ß, ligatures): no highlight then.
    if (at < 0 || fold(text).length !== text.length) return [text];
    return [text.slice(0, at), s("tspan", { class: "hit" }, text.slice(at, at + needle.length)), text.slice(at + needle.length)];
  };

  const open = (node) => send({ op: "open", file: node.file, line: node.line ?? 0 });
  const run = (node) => send(node.kind === "root" ? { op: "run", file: node.file } : { op: "run", file: node.file, line: node.scenario ? node.line : undefined });

  const select = (id) => {
    state.selected = id;
    for (const el of svg.querySelectorAll(".node.sel")) el.classList.remove("sel");
    if (id) svg.querySelector(`[data-id="${CSS.escape(id)}"]`)?.classList.add("sel");
    drawDetail();
  };

  const nodeEl = (node, needle) => {
    const size = SIZES[node.kind];
    const radius = node.kind === "scenario" ? node.h / 2 : 8;
    const group = s(
      "g",
      {
        class: `node ${node.kind}${node.branch != null ? ` b${node.branch}` : ""}${node.id === state.selected ? " sel" : ""}`,
        transform: `translate(${node.x} ${node.y})`,
        "data-id": node.id,
        onclick: (e) => {
          e.stopPropagation();
          select(node.id);
        },
        ondblclick: (e) => {
          e.stopPropagation();
          if (node.kind !== "root") open(node);
        },
      },
      s("title", null, [node.name, node.detail, node.tags.length ? node.tags.map((tag) => `#${tag}`).join(" ") : null].filter(Boolean).join("\n")),
      s("rect", { class: "box", width: node.w, height: node.h, rx: radius, ry: radius }),
      s(
        "text",
        { x: size.pad, y: node.h / 2, "font-size": size.font },
        nameSpans(node.text, needle),
        node.tagText ? s("tspan", { class: "tags", dx: 8, "font-size": size.font - 1, "font-weight": 400 }, node.tagText) : null,
      ),
    );
    // Run, at the end of the node, when the pointer is on it.
    const r = Math.min(9, node.h / 2 - 3);
    group.append(
      s(
        "g",
        {
          class: "run",
          transform: `translate(${node.w - r - 4} ${node.h / 2})`,
          onclick: (e) => {
            e.stopPropagation();
            run(node);
          },
        },
        s("title", null, t("Run")),
        s("circle", { r }),
        s("path", { d: `M${-r * 0.3} ${-r * 0.5} L${r * 0.55} 0 L${-r * 0.3} ${r * 0.5} Z` }),
      ),
    );
    return group;
  };

  const foldEl = (node) => {
    if (node.kind !== "spec" || !node.count) return null;
    const x = node.dir > 0 ? node.x + node.w + 9 : node.x - 9;
    return s(
      "g",
      {
        class: `fold b${node.branch}`,
        transform: `translate(${x} ${node.y + node.h / 2})`,
        onclick: (e) => {
          e.stopPropagation();
          state.folded.set(node.file, !node.folded);
          state.moved = true;
          draw();
        },
      },
      s("title", null, `${node.count} ${t("scenarios")}`),
      s("circle", { r: 9 }),
      s("text", null, node.folded ? String(node.count) : "−"),
    );
  };

  // ---------------------------------------------------------------- export as an image

  /** What of an element's look is written into the image: the page's style sheet stays here. */
  const LOOK = ["fill", "fill-opacity", "stroke", "stroke-width", "stroke-opacity", "stroke-dasharray", "stroke-linecap", "opacity",
    "font-family", "font-size", "font-weight", "font-style", "text-anchor", "dominant-baseline"];

  /**
   * The whole map as it is shown now (filter, folds, tags) as a standalone SVG: every node,
   * not only the part in view, in the theme the map has.
   */
  const picture = () => {
    const b = current.bounds;
    if (!viewport || !b || !Number.isFinite(b.x0) || !current.nodes.length) return null;
    const pad = 24;
    const width = Math.ceil(b.x1 - b.x0 + pad * 2);
    const height = Math.ceil(b.y1 - b.y0 + pad * 2);
    // The selection is of the moment, not of the map.
    const selected = [...viewport.querySelectorAll(".node.sel")];
    for (const el of selected) el.classList.remove("sel");
    const copy = viewport.cloneNode(true);
    // The live elements and their copies, side by side: the copy gets the look as attributes.
    const live = [viewport, ...viewport.querySelectorAll("*")];
    const copies = [copy, ...copy.querySelectorAll("*")];
    live.forEach((el, i) => {
      const to = copies[i];
      // What only the pointer brings out (run buttons), what is a control (an open fold),
      // and the selection are not part of the picture.
      const control = el.classList.contains("run") || (el.classList.contains("fold") && el.querySelector("text")?.textContent === "−");
      if (control || el.tagName === "title") return to.setAttribute("data-drop", "");
      const style = getComputedStyle(el);
      if (style.display === "none" || style.visibility === "hidden") return to.setAttribute("data-drop", "");
      for (const name of LOOK) {
        const value = style.getPropertyValue(name);
        if (value) to.setAttribute(name, value);
      }
      to.removeAttribute("class");
      to.removeAttribute("data-id");
    });
    for (const el of selected) el.classList.add("sel");
    for (const el of copy.querySelectorAll("[data-drop]")) el.remove();
    copy.setAttribute("transform", `translate(${pad - b.x0} ${pad - b.y0})`);
    const background = getComputedStyle(stage).backgroundColor || "#ffffff";
    const image = s("svg", { xmlns: SVG, width, height, viewBox: `0 0 ${width} ${height}` }, s("rect", { width, height, fill: background }), copy);
    return { text: `<?xml version="1.0" encoding="UTF-8"?>\n${new XMLSerializer().serializeToString(image)}`, width, height };
  };

  /** The SVG drawn on a canvas, twice as dense as the screen so that it stays sharp in a document. */
  const toPng = (image) =>
    new Promise((resolve, reject) => {
      // A browser draws no canvas larger than this; a very large map gets fewer pixels.
      const MAX = 8192;
      const scale = Math.min(2, MAX / image.width, MAX / image.height);
      const url = URL.createObjectURL(new Blob([image.text], { type: "image/svg+xml;charset=utf-8" }));
      const img = new Image();
      img.onload = () => {
        try {
          const canvas = document.createElement("canvas");
          canvas.width = Math.round(image.width * scale);
          canvas.height = Math.round(image.height * scale);
          canvas.getContext("2d").drawImage(img, 0, 0, canvas.width, canvas.height);
          canvas.toBlob((blob) => (blob ? resolve(blob) : reject(new Error("no image"))), "image/png");
        } catch (error) {
          reject(error);
        } finally {
          URL.revokeObjectURL(url);
        }
      };
      img.onerror = () => {
        URL.revokeObjectURL(url);
        reject(new Error("the map could not be drawn"));
      };
      img.src = url;
    });

  /** A file name of the project: "shop-mindmap", with the filter when there is one. */
  const pictureName = () => {
    const names = projects().map((p) => p.name).filter(Boolean);
    const tags = [...state.tags].slice(0, 3).join("-");
    const base = [names.length === 1 ? names[0] : "gauge", "mindmap", tags].filter(Boolean).join("-");
    return base.replace(/[^\p{L}\p{N}._-]+/gu, "-").slice(0, 80);
  };

  let exportNote = null;
  const said = (text, bad) => {
    if (!exportNote) return;
    exportNote.textContent = text;
    exportNote.classList.toggle("bad", !!bad);
    exportNote.hidden = !text;
    clearTimeout(said.timer);
    if (text) said.timer = setTimeout(() => (exportNote.hidden = true), 6000);
  };

  /** Saves the map as an image through the IDE's save dialog. */
  const exportAs = async (kind) => {
    const image = picture();
    if (!image) return said(t("There is nothing to export."), true);
    if (!api?.saveFile) return said(t("This version of the IDE cannot save a file from here."), true);
    try {
      const data = kind === "png" ? await toPng(image) : new Blob([image.text], { type: "image/svg+xml" });
      const label = kind === "png" ? "PNG image" : "SVG image";
      const path = await api.saveFile({ name: `${pictureName()}.${kind}`, data, filters: [{ name: label, extensions: [kind] }] });
      // No path: the user closed the dialog.
      if (path) said(t("Saved: {0}", path));
    } catch (error) {
      said(t("Could not export: {0}", String(error?.message ?? error)), true);
    }
  };

  let detail = null;
  const drawDetail = () => {
    if (!detail) return;
    const node = current.nodes.find((n) => n.id === state.selected);
    detail.hidden = !node;
    if (!node) return;
    detail.replaceChildren(
      h("span", { class: "name", title: node.name }, node.parent ? `${node.parent} › ${node.name}` : node.name),
      h("span", { class: "path", title: node.detail }, node.detail),
      ...node.tags.slice(0, 6).map((tag) => h("span", { class: "tag" }, `#${tag}`)),
      ...(node.kind === "root" ? [] : [h("button", { class: "btn", onclick: () => open(node) }, t("Open"))]),
      h("button", { class: "btn run", onclick: () => run(node) }, `▶ ${t("Run")}`),
    );
  };

  let stage = null;
  let counts = null;

  /** Lays the map out again and draws it; the view stays where the user put it. */
  const draw = () => {
    if (!stage) return;
    const shown = filtered();
    const filtering = Boolean(shown.needle) || state.tags.size > 0;
    current = layout(shown, filtering);
    const { totals } = shown;
    counts.textContent = t("{0} of {1} specifications · {2} of {3} scenarios", totals.shownSpecs, totals.specs, totals.shownScenarios, totals.scenarios);
    viewport = s(
      "g",
      null,
      current.links.map((link) => s("path", { class: `link ${link.kind} b${link.branch}`, d: curve(link) })),
      current.nodes.map((node) => [nodeEl(node, shown.needle), foldEl(node)]),
    );
    svg.replaceChildren(viewport);
    const none = !totals.shownSpecs;
    stage.querySelector(".empty").textContent = none
      ? state.model?.reading
        ? t("Reading the Gauge project…")
        : totals.specs
          ? t("Nothing matches the filter.")
          : t("No specifications yet.")
      : "";
    if (!current.nodes.some((n) => n.id === state.selected)) state.selected = null;
    if (state.moved) applyView();
    else fit();
    drawDetail();
  };

  /** The chosen tags as Gauge takes them: `a | b`, `a & b`. */
  const tagExpression = () => [...state.tags].join(state.all ? " & " : " | ");

  const tagBar = () => {
    const tags = allTags();
    const needle = fold(state.tagQuery.trim());
    const chips = tags
      .filter(([tag]) => state.tags.has(tag) || !needle || fold(tag).includes(needle))
      .sort((a, b) => Number(state.tags.has(b[0])) - Number(state.tags.has(a[0])))
      .map(([tag, count]) =>
        h(
          "button",
          {
            class: `tag${state.tags.has(tag) ? " on" : ""}`,
            onclick: () => {
              state.tags.has(tag) ? state.tags.delete(tag) : state.tags.add(tag);
              state.moved = false;
              render();
            },
          },
          tag,
          h("span", { class: "n" }, count),
        ),
      );
    return h(
      "div",
      { class: "tagbar" },
      h("span", { class: "label" }, t("Tags")),
      tags.length > 12
        ? h("input", {
            class: "tagfind",
            type: "search",
            placeholder: t("Find a tag…"),
            value: state.tagQuery,
            oninput: (e) => {
              state.tagQuery = e.target.value;
              const bar = e.target.closest(".tagbar");
              const fresh = tagBar();
              bar.querySelector(".tags").replaceWith(fresh.querySelector(".tags"));
            },
          })
        : null,
      h("div", { class: "tags" }, chips.length ? chips : h("span", { class: "label" }, tags.length ? "" : t("No tags in this project."))),
      h(
        "span",
        { class: "seg" },
        h("button", { class: state.all ? null : "on", title: t("Scenarios with any of the chosen tags"), onclick: () => ((state.all = false), (state.moved = false), render()) }, t("Any")),
        h("button", { class: state.all ? "on" : null, title: t("Scenarios with all of the chosen tags"), onclick: () => ((state.all = true), (state.moved = false), render()) }, t("All")),
      ),
      state.tags.size
        ? h(
            "button",
            {
              class: "btn run",
              title: `gauge run --tags "${tagExpression()}"`,
              onclick: () => send({ op: "run", file: `${projects()[0]?.root}/manifest.json`, tags: tagExpression() }),
            },
            `▶ ${t("Run these tags")}`,
          )
        : null,
      h(
        "button",
        {
          class: "btn clear",
          disabled: !state.tags.size && !state.query,
          onclick: () => {
            state.tags.clear();
            state.query = "";
            state.moved = false;
            render();
          },
        },
        t("Clear"),
      ),
    );
  };

  const setFolded = (folded) => {
    for (const project of projects()) for (const spec of project.specs) state.folded.set(spec.file, folded);
    state.moved = false;
    draw();
  };

  /** Builds the page; the map itself is drawn by `draw`. */
  const render = () => {
    const model = state.model;
    if (!model || model.error) {
      root.replaceChildren(h("div", { class: "stage" }, h("div", { class: "empty" }, model?.error ?? t("Loading…"))));
      stage = null;
      return;
    }
    const focused = document.activeElement?.classList.contains("search");
    const search = h("input", {
      class: "search",
      type: "search",
      placeholder: t("Find a specification or a scenario…"),
      title: t("Enter goes to the next match, Shift + Enter to the one before."),
      value: state.query,
      oninput: (e) => {
        state.query = e.target.value;
        state.moved = false;
        draw();
        root.querySelector(".tagbar .btn.clear").disabled = !state.tags.size && !state.query;
      },
      onkeydown: (e) => {
        if (e.key === "Enter" && state.query.trim()) {
          // Through what matches, one Enter at a time; Shift goes back.
          const needle = fold(state.query.trim());
          const hits = current.nodes.filter((n) => n.kind !== "root" && fold(n.name).includes(needle));
          if (!hits.length) return;
          const at = hits.findIndex((n) => n.id === state.selected);
          const next = hits[(at + (e.shiftKey ? -1 : 1) + hits.length) % hits.length];
          select(next.id);
          reveal(next);
          return;
        }
        if (e.key !== "Escape" || !state.query) return;
        e.target.value = state.query = "";
        state.moved = false;
        draw();
      },
    });
    counts = h("span", { class: "counts" });
    const bar = h(
      "div",
      { class: "bar" },
      search,
      counts,
      h("button", { class: `btn${state.showTags ? " on" : ""}`, title: t("Show the tags on the nodes"), onclick: () => ((state.showTags = !state.showTags), render()) }, "#"),
      h("button", { class: "btn", onclick: () => setFolded(false) }, t("Expand all")),
      h("button", { class: "btn", onclick: () => setFolded(true) }, t("Collapse all")),
      h("button", { class: "btn", title: t("Zoom out"), onclick: () => zoom(1 / 1.25) }, "−"),
      h("button", { class: "btn", title: t("Zoom in"), onclick: () => zoom(1.25) }, "+"),
      h("button", { class: "btn", title: t("Fit the map to the view"), onclick: () => fit(true) }, t("Fit")),
      h("button", { class: "btn", title: t("Reload"), onclick: load }, "⟳"),
      // The map as an image, for a document, a slide or a chat: the whole map as shown now.
      h(
        "span",
        { class: "drop look" },
        h(
          "button",
          {
            class: "btn",
            title: t("The colours of the map, on screen and in the exported image"),
            "data-act": "look",
            onclick: (e) => {
              e.stopPropagation();
              closeMenus(e.currentTarget.parentElement);
              e.currentTarget.parentElement.classList.toggle("open");
            },
          },
          `${t("Theme")} ▾`,
        ),
        h(
          "span",
          { class: "menu" },
          LOOKS.map(([id, name, hint]) =>
            h(
              "button",
              {
                class: id === state.look ? "on" : null,
                "data-look": id,
                title: t(hint),
                onclick: () => {
                  state.look = id;
                  send({ op: "look", look: id });
                  render();
                },
              },
              h("span", { class: "tick" }, id === state.look ? "✓" : ""),
              t(name),
            ),
          ),
        ),
      ),
      h(
        "span",
        { class: "drop export" },
        h(
          "button",
          {
            class: "btn",
            title: t("Save the whole map, as it is shown now, as an image"),
            "data-act": "export",
            onclick: (e) => {
              e.stopPropagation();
              closeMenus(e.currentTarget.parentElement);
              e.currentTarget.parentElement.classList.toggle("open");
            },
          },
          `${t("Export")} ▾`,
        ),
        h(
          "span",
          { class: "menu" },
          h("button", { "data-export": "png", title: t("For documents, slides and chats"), onclick: () => exportAs("png") }, t("PNG image")),
          h("button", { "data-export": "svg", title: t("Stays sharp at any size; can be edited"), onclick: () => exportAs("svg") }, t("SVG image")),
        ),
      ),
    );
    exportNote = h("div", { class: "exportnote", hidden: true });
    svg = s("svg", { class: "map" });
    stage = h(
      "div",
      { class: "stage", "data-look": state.look },
      svg,
      h("div", { class: "empty" }),
      h("div", { class: "clipnote" }, t("Part of the map is outside the view: drag to move, or press Fit.")),
      exportNote,
    );
    detail = h("div", { class: "detail" });
    root.replaceChildren(bar, tagBar(), stage, detail);
    if (focused) search.focus();

    // Drag the background to move, Ctrl + wheel to zoom, the wheel alone to scroll.
    let drag = null;
    svg.addEventListener("pointerdown", (e) => {
      if (e.button !== 0) return;
      drag = { x: e.clientX, y: e.clientY, vx: state.view.x, vy: state.view.y, moved: false };
    });
    svg.addEventListener("pointermove", (e) => {
      if (!drag) return;
      const dx = e.clientX - drag.x;
      const dy = e.clientY - drag.y;
      if (!drag.moved && Math.hypot(dx, dy) < 4) return;
      if (!drag.moved) {
        drag.moved = true;
        svg.setPointerCapture(e.pointerId);
        svg.classList.add("dragging");
      }
      state.view.x = drag.vx + dx;
      state.view.y = drag.vy + dy;
      state.moved = true;
      applyView();
    });
    const drop = () => {
      drag = null;
      svg.classList.remove("dragging");
    };
    svg.addEventListener("pointerup", drop);
    svg.addEventListener("pointercancel", drop);
    svg.addEventListener("click", () => select(null));
    svg.addEventListener("dblclick", () => fit(true));
    svg.addEventListener(
      "wheel",
      (e) => {
        e.preventDefault();
        const rect = svg.getBoundingClientRect();
        if (e.ctrlKey || e.metaKey) {
          zoom(Math.exp(-e.deltaY * 0.0022), e.clientX - rect.left, e.clientY - rect.top);
        } else {
          state.view.x -= e.shiftKey ? e.deltaY : e.deltaX;
          state.view.y -= e.shiftKey ? 0 : e.deltaY;
          state.moved = true;
          applyView();
        }
      },
      { passive: false },
    );
    draw();
  };

  window.addEventListener("resize", () => state.moved || fit());
  // A click anywhere closes the export menu.
  const closeMenus = (but) => {
    for (const el of root.querySelectorAll(".drop.open")) if (el !== but) el.classList.remove("open");
  };
  document.addEventListener("click", () => closeMenus());

  window.addEventListener("keydown", (e) => {
    const typing = /^(INPUT|TEXTAREA)$/.test(e.target.tagName);
    if (e.key === "/" && !typing) {
      e.preventDefault();
      root.querySelector(".search")?.focus();
    } else if (e.key === "Enter" && !typing && state.selected) {
      const node = current.nodes.find((n) => n.id === state.selected);
      if (node && node.kind !== "root") open(node);
    }
  });

  render();
  if (!api) {
    root.replaceChildren(h("div", { class: "stage" }, h("div", { class: "empty" }, "This page is shown inside OpenIDEA.")));
    return;
  }
  api.onMessage(receive);
  load();
  // The page may be ready before the plugin is: ask once more if nothing came.
  setTimeout(() => state.model || load(), 1500);
})();
