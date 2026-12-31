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
    tagOpen: false, // the list of every tag is open
    tagCur: 0, // the row of that list the keys are on
    look: "ide", // the theme of the map: the IDE's colours, or one of LOOKS
    folded: new Map(), // node id → closed by the user
    foldAll: null, // Expand all (false) or Collapse all (true), until the user opens or closes a node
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

  /**
   * A name as it is shown. Names typed on some systems (macOS) have their accents as
   * separate marks ("ê" + "́"), which the fonts of the IDE draw beside the letter instead
   * of on it: one character for each letter is what every font draws well.
   */
  const shown = (text) => String(text ?? "").normalize("NFC");

  /** The names of the model as shown, with what the search compares them by. */
  const prepare = (model) => {
    for (const project of model.projects ?? []) {
      project.name = shown(project.name);
      for (const spec of project.specs) {
        spec.name = shown(spec.name);
        spec.key = fold(spec.name);
        spec.pathKey = fold(spec.path);
        for (const scenario of spec.scenarios) {
          scenario.name = shown(scenario.name);
          scenario.key = fold(scenario.name);
        }
      }
    }
    return model;
  };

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
    state.model = prepare(message);
    // A large project is read in slices: asked again until it is whole (for some ten minutes at most).
    if (message.reading && retries < 500) {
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
  let tagsOf = null; // the model the tags were counted for, and the tags
  const allTags = () => {
    if (tagsOf?.model === state.model) return tagsOf.tags;
    const counts = new Map();
    for (const project of projects()) {
      for (const spec of project.specs) {
        const scenarios = spec.scenarios.length ? spec.scenarios : [{ tags: [] }];
        for (const scenario of scenarios) {
          for (const tag of new Set([...spec.tags, ...scenario.tags])) counts.set(tag, (counts.get(tag) ?? 0) + 1);
        }
      }
    }
    const tags = [...counts].sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]));
    tagsOf = { model: state.model, tags };
    return tags;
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
        const named = !needle || spec.key.includes(needle) || spec.pathKey.includes(needle);
        const scenarios = spec.scenarios.filter(
          (scenario) => tagsMatch([...spec.tags, ...scenario.tags]) && (named || scenario.key.includes(needle)),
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
    folder: { h: 30, pad: 12, font: 13, weight: 600, max: 420 },
    spec: { h: 30, pad: 12, font: 13, weight: 600, max: 320 },
    scenario: { h: 24, pad: 10, font: 12, weight: 400, max: 380 },
  };
  const GAP = { rootSpec: 72, specScenario: 52, rows: 6, blocks: 14, projects: 70 };
  /** More specifications than this are shown by folder: one link each from the project cannot be read. */
  const GROUP = 150;
  /** A folder with more specifications than this directly in it shows them in parts of this many. */
  const PART = 100;

  const canvas = document.createElement("canvas").getContext("2d");
  // Measuring text is what laying out thousands of nodes costs: every width is kept.
  const widths = new Map();
  let family = "";
  const measure = (text, size) => {
    const key = `${size.weight} ${size.font}|${text}`;
    let width = widths.get(key);
    if (width === undefined) {
      canvas.font = `${size.weight} ${size.font}px ${family}`;
      width = canvas.measureText(text).width;
      widths.set(key, width);
    }
    return width;
  };
  /** `text` cut to `width` pixels. */
  const cut = (text, size, width) => {
    if (measure(text, size) <= width) return text;
    // No name that long fits: the search starts from what could.
    let low = 0;
    let high = Math.min(text.length, Math.ceil(width / 3));
    while (low < high) {
      const mid = (low + high + 1) >> 1;
      if (measure(`${text.slice(0, mid)}…`, size) <= width) low = mid;
      else high = mid - 1;
    }
    return `${text.slice(0, low).trimEnd()}…`;
  };

  const label = (kind, name, tags) => {
    const size = SIZES[kind];
    let text = cut(name || "—", size, size.max);
    if (kind === "folder" && text !== name && name.includes("/")) {
      // Of a path too long, the end says which folder it is: …/payment/refund.
      const parts = name.split("/");
      while (parts.length > 1 && measure(`…/${parts.join("/")}`, size) > size.max) parts.shift();
      text = cut(`…/${parts.join("/")}`, size, size.max);
    }
    let width = measure(text, size);
    let shownTags = "";
    if (state.showTags && tags?.length) {
      shownTags = cut(tags.map((tag) => `#${tag}`).join(" "), { ...size, weight: 400, font: size.font - 1 }, 180);
      width += 8 + measure(shownTags, { ...size, weight: 400, font: size.font - 1 });
    }
    return { text, tagText: shownTags, w: Math.ceil(width) + size.pad * 2, h: size.h };
  };

  /** Whether a node with children is closed: as the user left it, else as Expand/Collapse all, else by itself. */
  const closed = (id, byItself) => state.folded.get(id) ?? state.foldAll ?? byItself;

  /**
   * The tree the map shows: the project, the folders of its specifications when there are
   * many of them, the specifications, their scenarios.
   */
  const tree = (shown, filtering) => {
    const { shownSpecs, shownScenarios } = shown.totals;
    const grouped = shownSpecs > GROUP;
    // By itself: folders stay closed while there is more below them than can be gone through
    // (a filter that leaves a few hundred specifications shows them),
    // scenarios while they would bury their specifications.
    const foldersClosed = !(filtering && shownSpecs <= 400);
    const scenariosClosed = shownScenarios > 250 && (!filtering || shownScenarios > 1500);
    const specItem = ({ spec, scenarios }) => {
      const id = `spec:${spec.file}`;
      return {
        id, kind: "spec", name: spec.name, key: spec.key, tags: spec.tags, detail: spec.path, file: spec.file, line: spec.line,
        count: scenarios.length, folded: scenarios.length > 0 && closed(id, scenariosClosed),
        children: scenarios.map((scenario) => ({
          id: `scenario:${spec.file}:${scenario.line}`, kind: "scenario", name: scenario.name, key: scenario.key, scenario: true,
          tags: [...new Set([...spec.tags, ...scenario.tags])], detail: `${spec.path}:${scenario.line + 1}`, file: spec.file, line: scenario.line,
          parent: spec.name, children: [],
        })),
      };
    };
    const folderItem = (id, name, detail, file, children) => {
      const specs = children.reduce((sum, child) => sum + (child.kind === "folder" ? child.count : 1), 0);
      return { id, kind: "folder", name, tags: [], detail, file, count: specs, folded: closed(id, foldersClosed), children };
    };
    return shown.projects.map(({ project, specs }) => {
      const rootItem = {
        id: `root:${project.root}`, kind: "root", name: project.name, tags: [], detail: project.root, file: `${project.root}/manifest.json`, folded: false,
      };
      if (!grouped) return { ...rootItem, children: specs.map(specItem) };
      // The folders, as the paths of the specifications give them.
      const top = { name: "", rel: "", dirs: new Map(), specs: [] };
      for (const entry of specs) {
        const parts = entry.spec.path.split(/[\\/]/);
        parts.pop();
        let at = top;
        for (const part of parts) {
          if (!at.dirs.has(part)) at.dirs.set(part, { name: part, rel: at.rel ? `${at.rel}/${part}` : part, dirs: new Map(), specs: [], base: entry.spec });
          at = at.dirs.get(part);
        }
        at.specs.push(entry);
      }
      const only = (dir) => (dir.dirs.size === 1 && !dir.specs.length ? dir.dirs.values().next().value : null);
      // More side by side than can be read: in parts, by their order.
      const parted = (all, rel) => {
        if (all.length <= GROUP) return all;
        const parts = [];
        for (let i = 0; i < all.length; i += PART) {
          const slice = all.slice(i, i + PART);
          const name = t(slice.every((item) => item.kind === "spec") ? "Specifications {0}–{1}" : "Folders {0}–{1}", i + 1, i + slice.length);
          parts.push(folderItem(`part:${project.root}:${rel}:${i}`, name, `${rel || "."} · ${slice[0].name} … ${slice[slice.length - 1].name}`, null, slice));
        }
        return parts;
      };
      // What every specification is under (specs/) says nothing: the map starts below it.
      let start = top;
      for (let next = only(start); next; next = only(start)) start = next;
      // One level of folders, each named by its path (payment/refund): a folder is one node
      // beside the project, however deep it is, and holds the specifications directly in it.
      const folders = [];
      const walk = (dir) => {
        for (const child of dir.dirs.values()) {
          if (child.specs.length) {
            const name = start.rel ? child.rel.slice(start.rel.length + 1) : child.rel;
            // Where the folder is on disk: the file of one of its specifications without its path.
            const base = child.base.file.slice(0, child.base.file.length - child.base.path.length);
            folders.push(folderItem(`dir:${project.root}:${child.rel}`, name, child.rel, `${base}${child.rel}`, parted(child.specs.map(specItem), child.rel)));
          }
          walk(child);
        }
      };
      walk(start);
      const inside = () => parted([...folders, ...start.specs.map(specItem)], start.rel);
      return { ...rootItem, children: inside(start) };
    });
  };

  /** Places the nodes from left to right: the project, (folders,) specifications, their scenarios. */
  const layout = (roots) => {
    const nodes = [];
    const links = [];
    // The room a node takes with what is open below it.
    const size = (item) => {
      item.box = label(item.kind, item.name, item.tags);
      item.open = item.folded ? [] : item.children;
      const gap = item.kind === "spec" ? GAP.rows : GAP.blocks;
      let inner = 0;
      for (const child of item.open) inner += size(child) + gap;
      item.inner = Math.max(0, inner - gap);
      item.height = Math.max(item.box.h, item.inner);
      return item.height;
    };
    // One direction, left to right; what is below a node in the order of the files, top to bottom.
    const place = (item, x, top, branch, parent) => {
      const { box } = item;
      const y = top + (item.height - box.h) / 2;
      const node = {
        id: item.id, kind: item.kind, branch, x, y, ...box, dir: 1, name: item.name, detail: item.detail, file: item.file, line: item.line,
        tags: item.tags, count: item.count ?? 0, folded: item.folded, scenario: item.scenario, parent: item.parent,
      };
      nodes.push(node);
      if (parent) {
        links.push({ kind: item.kind === "scenario" ? "scenario" : "spec", branch, from: [parent.edge, parent.y + parent.h / 2], to: [x, y + box.h / 2] });
      }
      // Links start past the fold button; the project has none.
      node.edge = item.kind === "root" ? x + box.w : x + box.w + 18;
      const childX = x + box.w + (item.kind === "root" ? GAP.rootSpec : GAP.specScenario);
      const gap = item.kind === "spec" ? GAP.rows : GAP.blocks;
      let childTop = top + (item.height - item.inner) / 2;
      item.open.forEach((child, index) => {
        // A colour for each branch of the project; eight, then they come round again.
        place(child, childX, childTop, item.kind === "root" ? index % 8 : branch, node);
        childTop += child.height + gap;
      });
    };
    let top = 0;
    for (const item of roots) {
      size(item);
      place(item, -item.box.w / 2, top, null, null);
      top += item.height + GAP.projects;
    }
    const bounds = nodes.reduce(
      (b, n) => ({ x0: Math.min(b.x0, n.x - 20), y0: Math.min(b.y0, n.y), x1: Math.max(b.x1, n.x + n.w + 20), y1: Math.max(b.y1, n.y + n.h) }),
      { x0: Infinity, y0: Infinity, x1: -Infinity, y1: -Infinity },
    );
    return { nodes, links, bounds };
  };

  // ---------------------------------------------------------------- drawing

  let current = { nodes: [], links: [], bounds: null, roots: [], needle: "" };
  let svg = null;
  let viewport = null;

  /** Below this scale no name can be read: the nodes are drawn as plain boxes. */
  const PLAIN = 0.3;
  /** What is drawn now: the part of the map, and whether with names. */
  let painted = null;
  let paintFrame = 0;

  /** The part of the map the view shows, in the map's own measures. */
  const inView = () => {
    const { width, height } = svg.getBoundingClientRect();
    const { x, y, k } = state.view;
    return { x0: -x / k, y0: -y / k, x1: (width - x) / k, y1: (height - y) / k, sized: width > 0 && height > 0 };
  };

  /**
   * Draws the nodes and links in and around the view: a map of thousands of nodes is only
   * drawn where it is looked at. `all` draws every node, for the exported image.
   */
  const paint = (all = false) => {
    cancelAnimationFrame(paintFrame);
    paintFrame = 0;
    if (!svg) return;
    const view = inView();
    const whole = all || !view.sized;
    const names = whole || state.view.k >= PLAIN;
    // Half a view more on every side: a short drag shows what is already drawn.
    const mx = (view.x1 - view.x0) * 0.5;
    const my = (view.y1 - view.y0) * 0.5;
    const area = whole
      ? { x0: -Infinity, y0: -Infinity, x1: Infinity, y1: Infinity }
      : { x0: view.x0 - mx, y0: view.y0 - my, x1: view.x1 + mx, y1: view.y1 + my };
    const nodes = current.nodes.filter((n) => n.x - 20 < area.x1 && n.x + n.w + 30 > area.x0 && n.y < area.y1 && n.y + n.h > area.y0);
    const links = current.links.filter(
      ({ from, to }) => from[0] < area.x1 && to[0] > area.x0 && Math.min(from[1], to[1]) < area.y1 && Math.max(from[1], to[1]) > area.y0,
    );
    viewport = s(
      "g",
      null,
      links.map((link) => s("path", { class: `link ${link.kind}${link.branch != null ? ` b${link.branch}` : ""}`, d: curve(link) })),
      nodes.map((node) => [nodeEl(node, current.needle, names), names ? foldEl(node) : null]),
    );
    svg.replaceChildren(viewport);
    painted = { area, names, whole };
    const { x, y, k } = state.view;
    viewport.setAttribute("transform", `translate(${x} ${y}) scale(${k})`);
  };

  /** Whether the view shows a part of the map that is not drawn. */
  const stale = () => {
    if (!painted || !current.bounds) return false;
    if (painted.whole) return true;
    if (painted.names !== state.view.k >= PLAIN) return true;
    const view = inView();
    const { area } = painted;
    const b = current.bounds;
    // Outside the map there is nothing to draw.
    return (
      Math.max(view.x0, b.x0) < area.x0 || Math.min(view.x1, b.x1) > area.x1 || Math.max(view.y0, b.y0) < area.y0 || Math.min(view.y1, b.y1) > area.y1
    );
  };

  const applyView = () => {
    const { x, y, k } = state.view;
    viewport?.setAttribute("transform", `translate(${x} ${y}) scale(${k})`);
    if (svg && !paintFrame && stale()) paintFrame = requestAnimationFrame(() => paint());
  };

  /** The scale a map too large for the view opens at: the names are easy to read. */
  const READABLE = 0.85;
  /**
   * The smallest scale a map is shrunk to by itself to be seen whole when it opens. A map of
   * a few specifications in a low window opened cut off at the top and the bottom, with a
   * note to press Fit: down to this scale it is shown whole (the names can still be read).
   */
  const WHOLE = 0.7;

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
    const k = whole ? Math.max(0.05, all) : all >= WHOLE ? all : READABLE;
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
    const k = Math.max(0.05, Math.min(3, state.view.k * factor));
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
  const run = (node) => node.file && send({ op: "run", file: node.file, line: node.scenario ? node.line : undefined });

  const select = (id) => {
    state.selected = id;
    for (const el of svg.querySelectorAll(".node.sel")) el.classList.remove("sel");
    if (id) svg.querySelector(`[data-id="${CSS.escape(id)}"]`)?.classList.add("sel");
    drawDetail();
  };

  /** Opens or closes what is below a node; the node stays where it is in the view. */
  const toggle = (node) => {
    state.folded.set(node.id, !node.folded);
    const { k } = state.view;
    const at = { x: node.x * k + state.view.x, y: node.y * k + state.view.y };
    state.moved = true;
    draw(() => {
      const now = current.nodes.find((n) => n.id === node.id);
      if (!now) return;
      state.view.x = at.x - now.x * k;
      state.view.y = at.y - now.y * k;
    });
  };

  const nodeEl = (node, needle, names = true) => {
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
          if (node.kind === "folder") toggle(node);
          else if (node.kind !== "root") open(node);
        },
      },
      s("rect", { class: "box", width: node.w, height: node.h, rx: radius, ry: radius }),
    );
    // Too small to read: the box alone says where the node is.
    if (!names) return group;
    group.append(
      s("title", null, [node.name, node.detail, node.tags.length ? node.tags.map((tag) => `#${tag}`).join(" ") : null].filter(Boolean).join("\n")),
      s(
        "text",
        { x: size.pad, y: node.h / 2, "font-size": size.font },
        nameSpans(node.text, needle),
        node.tagText ? s("tspan", { class: "tags", dx: 8, "font-size": size.font - 1, "font-weight": 400 }, node.tagText) : null,
      ),
    );
    if (!node.file) return group;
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
    if ((node.kind !== "spec" && node.kind !== "folder") || !node.count) return null;
    const text = node.folded ? String(node.count) : "−";
    // A circle for what fits one, a pill for the counts of a large project.
    const half = Math.max(9, 4 + text.length * 3.2);
    return s(
      "g",
      {
        class: `fold${node.branch != null ? ` b${node.branch}` : ""}`,
        transform: `translate(${node.x + node.w + half} ${node.y + node.h / 2})`,
        onclick: (e) => {
          e.stopPropagation();
          toggle(node);
        },
      },
      s("title", null, `${node.count} ${node.kind === "folder" ? t("specifications") : t("scenarios")}`),
      s("rect", { class: "knob", x: -half, y: -9, width: half * 2, height: 18, rx: 9, ry: 9 }),
      s("text", null, text),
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
    // Every node, with its name: the view only draws what it shows.
    paint(true);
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
    paint();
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
      ...[
      h("span", { class: "name", title: node.name }, node.parent ? `${node.parent} › ${node.name}` : node.name),
      h("span", { class: "path", title: node.detail }, node.detail),
      ...node.tags.slice(0, 6).map((tag) =>
        h("button", { class: `tag${state.tags.has(tag) ? " on" : ""}`, title: t("Filter the map by this tag"), onclick: () => toggleTag(tag) }, `#${tag}`),
      ),
      node.kind === "folder" ? h("span", { class: "tag" }, `${node.count} ${t("specifications")}`) : null,
      node.kind === "folder" ? h("button", { class: "btn", onclick: () => toggle(node) }, node.folded ? t("Expand") : t("Collapse")) : null,
      node.kind === "spec" || node.kind === "scenario" ? h("button", { class: "btn", onclick: () => open(node) }, t("Open")) : null,
      node.file ? h("button", { class: "btn run", onclick: () => run(node) }, `▶ ${t("Run")}`) : null,
      ].filter(Boolean),
    );
  };

  let stage = null;
  let counts = null;

  /**
   * Lays the map out again and draws it; the view stays where the user put it, or where
   * `placed` puts it once the nodes have their places.
   */
  const draw = (placed) => {
    if (!stage) return;
    const found = filtered();
    const filtering = Boolean(found.needle) || state.tags.size > 0;
    const fontNow = getComputedStyle(document.body).fontFamily || "sans-serif";
    if (fontNow !== family) widths.clear();
    family = fontNow;
    const roots = tree(found, filtering);
    current = { ...layout(roots), roots, needle: found.needle };
    const { totals } = found;
    counts.textContent =
      t("{0} of {1} specifications · {2} of {3} scenarios", totals.shownSpecs, totals.specs, totals.shownScenarios, totals.scenarios) +
      (state.model?.reading ? ` · ${t("still reading the project…")}` : "") +
      (state.model?.left ? ` · ${t("{0} more specifications are not drawn: the project is too large for one map", state.model.left)}` : "");
    const none = !totals.shownSpecs;
    stage.querySelector(".empty").textContent = none
      ? state.model?.reading
        ? t("Reading the Gauge project…")
        : totals.specs
          ? t("Nothing matches the filter.")
          : t("No specifications yet.")
      : "";
    if (!current.nodes.some((n) => n.id === state.selected)) state.selected = null;
    painted = null;
    placed?.();
    if (state.moved) applyView();
    else fit();
    paint();
    drawDetail();
  };

  /** What the search finds, in the order of the map, whether its folder is open or not: [node id, the ids above it]. */
  const hits = (needle) => {
    const out = [];
    const walk = (item, above) => {
      if (item.kind !== "root" && item.key?.includes(needle)) out.push({ id: item.id, above });
      for (const child of item.children) walk(child, [...above, item]);
    };
    for (const item of current.roots) walk(item, []);
    return out;
  };

  /** Selects the next thing the search finds and brings it into view, opening what it is in. */
  const nextHit = (back) => {
    const found = hits(fold(state.query.trim()));
    if (!found.length) return;
    const at = found.findIndex((hit) => hit.id === state.selected);
    const next = found[(at + (back ? -1 : 1) + found.length) % found.length];
    const shut = next.above.filter((item) => item.folded);
    for (const item of shut) state.folded.set(item.id, false);
    if (shut.length) draw();
    const node = current.nodes.find((n) => n.id === next.id);
    if (!node) return;
    state.selected = node.id;
    // Found is to be read: not at a scale where the names are gone.
    if (state.view.k < READABLE) state.view.k = 1;
    reveal(node);
    paint();
    drawDetail();
  };

  /** The chosen tags as Gauge takes them: `a | b`, `a & b`. */
  const tagExpression = () => [...state.tags].join(state.all ? " & " : " | ");

  /** Chooses a tag, or takes it back; the map follows, the bar stays as it is under the pointer. */
  const toggleTag = (tag) => {
    state.tags.has(tag) ? state.tags.delete(tag) : state.tags.add(tag);
    filterChanged();
  };
  const filterChanged = () => {
    state.foldAll = null;
    state.moved = false;
    draw();
    refreshTagBar();
  };
  /** The tag bar again, with the list of tags as it was: open, scrolled, the caret in its box. */
  const refreshTagBar = () => {
    const old = root.querySelector(".tagbar");
    if (!old) return;
    const typing = document.activeElement?.classList.contains("tagfind");
    const scrolled = old.querySelector(".tagmenu")?.scrollTop ?? 0;
    const fresh = tagBar();
    old.replaceWith(fresh);
    const menu = fresh.querySelector(".tagmenu");
    if (menu) menu.scrollTop = scrolled;
    if (typing) fresh.querySelector(".tagfind")?.focus();
    fresh.querySelector(".tagmenu .cur")?.scrollIntoView({ block: "nearest" });
  };

  /** Up to this many tags are all on the bar, one click each; more are chosen from a list. */
  const TAGS_ON_BAR = 24;
  /** The rows of the list drawn at once; typing narrows it down. */
  const TAGS_LISTED = 200;

  /** The tags the list offers for what is typed: those that start with it first, then the most used. */
  const offered = () => {
    const needle = fold(state.tagQuery.trim());
    const tags = allTags();
    if (!needle) return tags;
    const found = tags.filter(([tag]) => fold(tag).includes(needle));
    return [...found.filter(([tag]) => fold(tag).startsWith(needle)), ...found.filter(([tag]) => !fold(tag).startsWith(needle))];
  };

  /** The list of every tag, under the box it is searched from. */
  const tagMenu = () => {
    const rows = offered();
    const some = rows.slice(0, TAGS_LISTED);
    state.tagCur = Math.max(0, Math.min(state.tagCur, some.length - 1));
    return h(
      "div",
      // The pointer chooses without taking the caret out of the box.
      { class: "tagmenu", onmousedown: (e) => e.preventDefault() },
      some.map(([tag, count], index) =>
        h(
          "button",
          { class: `opt${state.tags.has(tag) ? " on" : ""}${index === state.tagCur ? " cur" : ""}`, "data-tag": tag, onclick: () => ((state.tagCur = index), toggleTag(tag)) },
          h("span", { class: "tick" }, state.tags.has(tag) ? "✓" : ""),
          h("span", { class: "name" }, tag),
          h("span", { class: "n", title: t("Scenarios with this tag") }, count),
        ),
      ),
      some.length ? null : h("div", { class: "note" }, t("No tag matches.")),
      rows.length > some.length ? h("div", { class: "note" }, t("{0} more: type to narrow down", rows.length - some.length)) : null,
      h("div", { class: "note keys" }, t("↑ ↓ to move · Enter to choose · Esc to close")),
    );
  };

  const tagBar = () => {
    const tags = allTags();
    const many = tags.length > TAGS_ON_BAR;
    const chip = (tag, count, chosen) =>
      h(
        "button",
        { class: `tag${chosen ? " on" : ""}`, title: chosen && many ? t("Remove from the filter") : null, onclick: () => toggleTag(tag) },
        tag,
        many && chosen ? h("span", { class: "x" }, "×") : h("span", { class: "n" }, count),
      );
    const countOf = new Map(tags);
    // A few tags: all of them, where they always are. Many: the chosen ones, then the most used ones for one click.
    const chips = many
      ? [...[...state.tags].map((tag) => chip(tag, countOf.get(tag) ?? 0, true)), ...tags.filter(([tag]) => !state.tags.has(tag)).slice(0, 12).map(([tag, count]) => chip(tag, count, false))]
      : tags.map(([tag, count]) => chip(tag, count, state.tags.has(tag)));
    const openMenu = (open) => {
      if (state.tagOpen === open) return;
      state.tagOpen = open;
      refreshTagBar();
    };
    return h(
      "div",
      { class: `tagbar${many ? " many" : ""}` },
      h("span", { class: "label" }, t("Tags")),
      many
        ? h(
            "span",
            { class: "tagpick" },
            h("input", {
              class: "tagfind",
              type: "search",
              placeholder: t("Choose among {0} tags…", tags.length),
              title: t("Type a part of a tag; Enter chooses it"),
              value: state.tagQuery,
              onfocus: () => openMenu(true),
              onclick: () => openMenu(true),
              oninput: (e) => {
                state.tagQuery = e.target.value;
                state.tagCur = 0;
                state.tagOpen = true;
                refreshTagBar();
              },
              onkeydown: (e) => {
                const rows = offered().slice(0, TAGS_LISTED);
                if (e.key === "ArrowDown" || e.key === "ArrowUp") {
                  e.preventDefault();
                  state.tagOpen = true;
                  state.tagCur = (state.tagCur + (e.key === "ArrowDown" ? 1 : -1) + rows.length) % Math.max(1, rows.length);
                  refreshTagBar();
                } else if (e.key === "Enter" && rows[state.tagCur]) {
                  e.preventDefault();
                  // Chosen: the box is free for the next tag.
                  const [chosen] = rows[state.tagCur];
                  if (state.tagQuery) {
                    state.tagQuery = "";
                    state.tagCur = 0;
                  }
                  toggleTag(chosen);
                } else if (e.key === "Escape") {
                  e.stopPropagation();
                  state.tagQuery = "";
                  state.tagOpen = false;
                  refreshTagBar();
                  e.target.blur();
                } else if (e.key === "Backspace" && !state.tagQuery && state.tags.size) {
                  // In an empty box, Backspace takes back the tag chosen last.
                  toggleTag([...state.tags].pop());
                }
              },
            }),
            state.tagOpen ? tagMenu() : null,
          )
        : null,
      h("div", { class: "tags" }, chips.length ? chips : h("span", { class: "label" }, t("No tags in this project."))),
      // Any or all only means something with two tags; with a few tags on the bar it is always there.
      !many || state.tags.size > 1
        ? h(
            "span",
            { class: "seg" },
            h("button", { class: state.all ? null : "on", title: t("Scenarios with any of the chosen tags"), onclick: () => ((state.all = false), filterChanged()) }, t("Any")),
            h("button", { class: state.all ? "on" : null, title: t("Scenarios with all of the chosen tags"), onclick: () => ((state.all = true), filterChanged()) }, t("All")),
          )
        : null,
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
            state.foldAll = null;
            state.moved = false;
            render();
          },
        },
        t("Clear"),
      ),
    );
  };

  const setFolded = (folded) => {
    state.folded.clear();
    state.foldAll = folded;
    state.moved = false;
    draw();
  };

  /** Builds the page; the map itself is drawn by `draw`. */
  const render = () => {
    const model = state.model;
    if (!model || model.error) {
      // (Turned off in the settings: the note comes with a button that goes there.)
      const go = model?.settings ? h("button", { class: "btn go", onclick: () => send({ op: "settings" }) }, model.settings) : null;
      root.replaceChildren(h("div", { class: "stage" }, h("div", { class: "empty" }, h("div", null, model?.error ?? t("Loading…")), go)));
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
        state.foldAll = null; // a new question: what it finds is shown as the map shows by itself
        state.moved = false;
        draw();
        root.querySelector(".tagbar .btn.clear").disabled = !state.tags.size && !state.query;
      },
      onkeydown: (e) => {
        if (e.key === "Enter" && state.query.trim()) {
          // Through what matches, one Enter at a time; Shift goes back.
          nextHit(e.shiftKey);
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
      // Words on the buttons: "#" and "⟳" had to be pointed at to be understood.
      h("button", { class: `btn tags-toggle${state.showTags ? " on" : ""}`, "aria-pressed": String(!!state.showTags), title: t("Show the tags on the nodes"), onclick: () => ((state.showTags = !state.showTags), render()) }, t("Tags")),
      h("button", { class: "btn", onclick: () => setFolded(false) }, t("Expand all")),
      h("button", { class: "btn", onclick: () => setFolded(true) }, t("Collapse all")),
      h("button", { class: "btn", title: t("Zoom out"), onclick: () => zoom(1 / 1.25) }, "−"),
      h("button", { class: "btn", title: t("Zoom in"), onclick: () => zoom(1.25) }, "+"),
      h("button", { class: "btn", title: t("Fit the map to the view"), onclick: () => fit(true) }, t("Fit")),
      h("button", { class: "btn reload", title: t("Read the specifications again"), onclick: load }, t("Reload")),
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
      h("div", { class: "clipnote" }, t("The map is larger than this window: drag to move, or press Fit to see all of it.")),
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
  document.addEventListener("click", (e) => {
    closeMenus();
    // A click outside the list of tags closes it.
    if (state.tagOpen && !e.target.closest?.(".tagpick")) {
      state.tagOpen = false;
      refreshTagBar();
    }
  });

  window.addEventListener("keydown", (e) => {
    const typing = /^(INPUT|TEXTAREA)$/.test(e.target.tagName);
    if (e.key === "/" && !typing) {
      e.preventDefault();
      root.querySelector(".search")?.focus();
    } else if (e.key === "Enter" && !typing && state.selected) {
      const node = current.nodes.find((n) => n.id === state.selected);
      if (node?.kind === "folder") toggle(node);
      else if (node && node.kind !== "root") open(node);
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
