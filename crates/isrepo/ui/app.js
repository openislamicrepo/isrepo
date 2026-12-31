import { save as saveText, visit } from "./bridge.js";
import { h, button, icon, call, t, ui, speak, MENU, SCALES, GROUPS, category, century, died, editionName, plainNote, groupOf, inLanguage, languageName, megabytes, number, report, toast } from "./lib.js";
import { cover, row, spine } from "./books.js";
import { lasting } from "./share.js";
import { citing } from "./cite.js";
import { notes } from "./notes.js";
import { documents } from "./docs.js";
import { follow, theming, wear } from "./themes.js";
import { known, settings } from "./settings.js";
import { workspace } from "./workspace.js";

const $ = (id) => document.getElementById(id);
const VIEWS = ["library", "mine", "notes", "docs", "settings", "work"];
const PER_SHELF = 40;
const PER_LIST = 60;

let info;
let state = known(null);
const query = { text: "", category: null, language: null, source: null, century: null, ...plainSearch() };
let detailed = false;

/** What the detailed search adds to a query. */
function plainSearch() {
  return { oir: null, title: null, author: null, imprint: null, ce: false, from: null, to: null, corrected: false, saved: false, sort: null };
}
let desk;

// The reader's shelf and settings, written a moment after the last change.
let writing;
function save(read) {
  if (read) {
    state.recent = [{ ...read, time: Date.now() }, ...state.recent.filter((r) => r.id !== read.id || r.edition !== read.edition)].slice(0, 40);
  }
  clearTimeout(writing);
  writing = setTimeout(() => call("save_state", { state }).catch(() => {}), 600);
}

function dress() {
  wear(state.theme);
  document.documentElement.style.fontSize = `${SCALES[state.scale] * 100}%`;
  desk?.redress();
}

// ---- Library ----

// Shelves or a list. The button counts for now, the settings say how the library opens.
let look = "shelves";
let listed = 0;
let stale = 0;

function library() {
  const field = h("input", {
    type: "search", value: query.text, placeholder: t.ph, "aria-label": t.search, dir: "auto", enterkeyhint: "search", autocomplete: "off", spellcheck: "false",
    oninput: (e) => { query.text = e.target.value; clearTimeout(stale); stale = setTimeout(fill, 180); },
  });
  const choose = (label, value, options, onchange) => h("label.choose", {}, h("span", {}, label), h("select", { onchange: (e) => { onchange(e.target.value || null); fill(); } },
    options.map((o) => (Array.isArray(o) ? h("option", { value: o[0], selected: o[0] === (value ?? "") }, o[1]) : o))));
  const option = (id) => h("option", { value: id, selected: query.category?.[0] === id && query.category.length === 1 }, category(id));
  const subjects = [["", t.all], ...Object.keys(GROUPS).map((g) => h("optgroup", { label: t.groups[g] }, GROUPS[g].map(option))), option("other")];
  const languages = Object.keys(info.languages).map((l) => [l, languageName(l)]).sort((a, b) => a[1].localeCompare(b[1], ui));
  $("library").replaceChildren(
    h("header.head", {},
      h("div.strip", { "aria-hidden": "true" }),
      h("label.search", {}, icon("search"), field),
      h("div.filters", {},
        choose(t.subject, null, subjects, (v) => { query.category = v && [v]; }),
        choose(t.language, query.language, [["", t.all_lang], ...languages], (v) => { query.language = v; }),
        h("button.plain.detail", { type: "button", "aria-expanded": String(detailed), "aria-controls": "detail", onclick: () => { detailed = !detailed; library(); } }, icon("detail"), h("span", {}, t.adv.open)),
        h("div.switch", { role: "group" }, ["shelves", "list"].map((v) =>
          h("button", { type: "button", "data-view": v, title: v === "list" ? t.v_list : t.v_shelf, "aria-label": v === "list" ? t.v_list : t.v_shelf,
            onclick: () => { look = v; query.century = null; if (v === "shelves") { query.text = ""; Object.assign(query, plainSearch(), { source: usual() }); } library(); } }, icon(v === "list" ? "contents" : "shelves")))))),
    ...(detailed ? [detail()] : []),
    h("div.body", { id: "results" }));
  return fill();
}

const others = () => [...info.sources].sort((a, b) => a.name.localeCompare(b.name));
const usual = () => (state.others ? null : "oir");
const refined = () => query.source !== usual() || Object.entries(plainSearch()).some(([key, value]) => key !== "ce" && query[key] !== value);

/** An ID names one work, so nothing else counts beside it. */
const asked = () => (query.oir ? { text: `oir-${query.oir}` } : query);

/** The fields of the detailed search. Every change searches at once. */
function detail() {
  const a = t.adv;
  const later = () => { clearTimeout(stale); stale = setTimeout(fill, 250); };
  const text = (key, label, hint) => h("label.field", {}, h("span", {}, label),
    h("input", { type: "text", value: query[key] ?? "", placeholder: hint, dir: "auto", autocomplete: "off", spellcheck: "false", oninput: (e) => { query[key] = e.target.value.trim() || null; later(); } }));
  // Arabic and Persian digits are years too.
  const digits = (value) => value.replace(/[\u0660-\u0669\u06f0-\u06f9]/g, (d) => d.charCodeAt(0) & 15).replace(/\D/g, "");
  const year = (key, label) => h("label.field", {}, h("span", {}, label),
    h("input", { type: "text", inputmode: "numeric", maxlength: 4, dir: "ltr", autocomplete: "off", value: query[key] ?? "", oninput: (e) => { e.target.value = digits(e.target.value); query[key] = e.target.value ? Number(e.target.value) : null; later(); } }));
  const choose = (label, value, options, onchange) => h("label.field", {}, h("span", {}, label),
    h("select", { onchange: (e) => { onchange(e.target.value || null); fill(); } }, options.map(([id, name]) => h("option", { value: id, selected: id === (value ?? "") }, name))));
  const tick = (key, label) => h("label.tick", {}, h("input", { type: "checkbox", checked: query[key], onchange: (e) => { query[key] = e.target.checked; fill(); } }), h("span", {}, label));
  const id = h("label.field", {}, h("span", {}, "OIR ID"),
    h("input", { type: "text", inputmode: "numeric", dir: "ltr", autocomplete: "off", placeholder: "oir-000011", value: query.oir ? `oir-${query.oir}` : "",
      oninput: (e) => { query.oir = digits(e.target.value).slice(0, 6) || null; later(); } }));
  const calendar = h("div.segments", { role: "group", "aria-label": a.died }, [[false, a.ah], [true, a.ce]].map(([ce, name]) =>
    h("button", { type: "button", "aria-pressed": String(query.ce === ce), onclick: (e) => {
      query.ce = ce;
      for (const b of calendar.children) b.setAttribute("aria-pressed", String(b === e.currentTarget));
      if (query.from !== null || query.to !== null) fill();
    } }, name)));
  const sources = [["", a.sources], ["oir", "Open Islamic Repo"], ...others().map((s) => [s.id, s.name])];
  return h("section.detailed", { id: "detail", "aria-label": a.open },
    id, text("title", a.title), text("author", a.author),
    h("fieldset.years", {}, h("legend", {}, a.died), calendar, year("from", a.from), year("to", a.to)),
    text("imprint", a.imprint, a.imprint_ph),
    choose(t.src, query.source, sources, (v) => { query.source = v; }),
    choose(a.sort, query.sort, [["", a.best], ["oldest", a.oldest], ["newest", a.newest], ["title", a.title], ["author", a.author], ["longest", a.longest]], (v) => { query.sort = v; }),
    h("div.ticks", {}, tick("corrected", a.corrected), tick("saved", a.saved)),
    h("p.tip", {}, a.tip));
}

/** The choices of the detailed search in short, each with a way to drop it. */
function chosen() {
  const a = t.adv;
  const chip = (label, drop) => h("button.chip", { type: "button", onclick: () => { drop(); library(); } }, h("bdi", {}, label), icon("close"));
  const chips = [["title", a.title], ["author", a.author], ["imprint", a.imprint]].filter(([key]) => query[key]).map(([key, name]) => chip(`${name}: ${query[key]}`, () => { query[key] = null; }));
  if (query.oir) chips.push(chip(`OIR ID: oir-${query.oir.padStart(6, "0")}`, () => { query.oir = null; }));
  if (query.source !== usual()) chips.push(chip(query.source === "oir" ? "Open Islamic Repo" : info.sources.find((s) => s.id === query.source)?.name ?? a.sources, () => { query.source = usual(); }));
  if (query.from !== null || query.to !== null) chips.push(chip(`${query.ce ? a.ce : a.ah} ${query.from ?? "…"} – ${query.to ?? "…"}`, () => { query.from = null; query.to = null; }));
  if (query.corrected) chips.push(chip(a.corrected, () => { query.corrected = false; }));
  if (query.saved) chips.push(chip(a.saved, () => { query.saved = false; }));
  if (query.sort) chips.push(chip(query.sort === "title" || query.sort === "author" ? `${a.sort}: ${a[query.sort]}` : a[query.sort], () => { query.sort = null; }));
  if (chips.length > 1) chips.push(h("button.clear", { type: "button", onclick: () => { Object.assign(query, plainSearch(), { source: usual() }); library(); } }, a.clear));
  return chips;
}

const nearing = new IntersectionObserver((entries) => {
  for (const { isIntersecting, target } of entries) if (isIntersecting) target.dispatchEvent(new Event("near"));
}, { rootMargin: "600px" });

async function fill() {
  clearTimeout(stale);
  const turn = ++listed;
  const listing = look === "list" || query.text.trim() || query.century !== null || refined();
  for (const b of document.querySelectorAll(".switch button")) b.setAttribute("aria-pressed", String((b.dataset.view === "list") === Boolean(listing)));
  const parts = listing ? await list(turn) : await shelves();
  if (turn !== listed) return;
  nearing.disconnect();
  const results = $("results");
  results.replaceChildren(...parts);
  for (const e of results.querySelectorAll("[data-near]")) nearing.observe(e);
  // The fields of the detailed search stay where the reader is typing.
  const top = detailed ? Math.max(results.offsetTop - document.querySelector("#library .head").offsetHeight, 0) : 0;
  if ($("library").scrollTop > top) $("library").scrollTop = top;
}

async function shelves() {
  const counts = Object.entries(await call("centuries", { query })).map(([c, n]) => [Number(c), n]);
  // The works of other repositories stand after those of our own.
  counts.sort((a, b) => (a[0] || 99) - (b[0] || 99));
  if (!counts.length) return [h("p.empty", {}, t.none)];
  const reading = state.recent.length ? await recent(12) : null;
  return [reading, ...counts.map(([c, n]) => shelf(century(c), n, (from) => call("works", { query: { ...query, century: c }, from, count: PER_SHELF, ui }), c))].filter(Boolean);
}

/** One board with books. More of them come as the reader moves along it. */
function shelf(title, total, load, c) {
  let from = 0;
  let busy = false;
  const board = h("div.board", { "data-near": true, onnear: more, onscroll: () => { arrows(); if (Math.abs(board.scrollLeft) + board.clientWidth * 2 > board.scrollWidth) more(); } });
  const slide = (by) => board.scrollBy({ left: by * board.clientWidth * 0.8 * (t.dir === "rtl" ? -1 : 1), behavior: "smooth" });
  const back = button("back", t.prev, () => slide(-1));
  const on = button("forward", t.next, () => slide(1));
  function arrows() {
    const at = Math.abs(board.scrollLeft);
    back.disabled = at < 4;
    on.disabled = from >= total && at + board.clientWidth > board.scrollWidth - 4;
  }
  async function more() {
    if (busy || from >= total) return;
    busy = true;
    try {
      const page = await load(from);
      from += page.rows.length || total;
      board.append(...page.rows.map(spine));
    } catch (error) {
      report(error);
    }
    busy = false;
    arrows();
  }
  return h("section.shelf", {},
    h("header", {},
      h("h2", {}, c === undefined ? title : h("button", { type: "button", onclick: () => { query.century = c; fill(); } }, title)),
      h("span", {}, number(total)), back, on),
    board);
}

async function list(turn) {
  const load = (from) => call("works", { query: asked(), from, count: PER_LIST, ui });
  const head = await load(0);
  if (turn !== listed) return [];
  if (!head.total) return [h("p.count", {}, chosen()), h("p.empty", {}, t.none)];
  const rows = h("div.rows");
  let shown = 0;
  const add = (page) => {
    for (const work of page.rows) {
      if (shown === head.ours && head.ours < head.total) rows.append(h("h2.divide", {}, t.elsewhere));
      rows.append(row(work));
      shown += 1;
    }
  };
  add(head);
  let busy = false;
  const end = h("div.end", { "data-near": true, onnear: async () => {
    while (!busy && turn === listed && shown < head.total && end.getBoundingClientRect().top < innerHeight + 600) {
      busy = true;
      try {
        add(await load(shown));
      } finally {
        busy = false;
      }
    }
  } });
  const chip = query.century === null ? null : h("button.chip", { type: "button", onclick: () => { query.century = null; fill(); } }, century(query.century), icon("close"));
  return [h("p.count", {}, chip, chosen(), t.results.replace("{n}", number(head.total))), rows, end];
}

// ---- The reader's own books ----

async function recent(count) {
  const ids = [...new Set(state.recent.map((r) => r.id))].slice(0, count);
  // A newer catalogue may have fewer editions of a work.
  const works = (await call("rows", { ids, ui })).filter((w) => state.recent.find((r) => r.id === w.id).edition < w.editions);
  if (!works.length) return null;
  const card = (work) => {
    const read = state.recent.find((r) => r.id === work.id);
    const part = Math.round((read.at / Math.max(read.of - 1, 1)) * 100);
    return h("a.card", { href: `#/r/${work.id}/${read.edition}` }, cover(work),
      h("span", {}, h("strong", { dir: "auto" }, work.title), h("small", { dir: "auto" }, work.author), h("progress", { max: 100, value: part, "aria-label": `${part}%` })));
  };
  return h("section.recent", {}, h("h2", {}, t.cont), h("div.cards", {}, works.map(card)));
}

async function mine() {
  const kept = await call("shelf");
  const [reading, favourites, works] = await Promise.all([recent(40), call("rows", { ids: state.favourites, ui }), call("rows", { ids: [...new Set(kept.editions.map((e) => e.id))], ui })]);
  const tabs = desk.open();
  // Where there is no room for the tabs, this is the way back to them.
  const parts = [tabs.length ? h("section.tabs-here", {}, h("h2", {}, t.desk.tabs), h("div.actions", {}, tabs.map((x) => h("button.plain", { type: "button", onclick: () => desk.go(x) }, icon({ r: "text", d: "docs", c: "compare" }[x.key[0]]), h("span", { dir: "auto" }, x.name))))) : null, reading];
  if (favourites.length) parts.push(h("section.shelf", {}, h("header", {}, h("h2", {}, t.fav), h("span", {}, number(favourites.length))), h("div.board.wrap", {}, favourites.map(spine))));
  if (works.length) parts.push(h("section", {}, h("h2", {}, t.kept), h("p.count", {}, t.room.replace("{n}", megabytes(kept.bytes))), h("div.rows", {}, works.map((w) => row(w)))));
  const some = parts.filter(Boolean);
  $("mine").replaceChildren(h("header.head", {}, h("div.strip", { "aria-hidden": "true" }), h("h1", {}, t.mine)), h("div.body", {}, some.length ? some : h("p.empty", {}, t.empty)));
}

// ---- One work ----

async function work(id) {
  const section = $("work");
  const w = await call("work", { id, ui });
  const editions = w.editions_list;
  // The reader's own language first, then the main edition.
  editions.sort((a, b) => (b.language === ui) - (a.language === ui) || b.primary - a.primary || a.index - b.index);
  const readable = editions.filter((e) => e.readable);
  const last = state.recent.find((r) => r.id === id);
  const best = editions.find((e) => e.index === last?.edition) ?? readable.find((e) => !e.ocr) ?? readable[0];
  const favourite = () => state.favourites.includes(id);
  const star = h("button.plain", { type: "button", "aria-pressed": String(favourite()), onclick: () => {
    state.favourites = favourite() ? state.favourites.filter((f) => f !== id) : [id, ...state.favourites];
    save();
    star.setAttribute("aria-pressed", String(favourite()));
    star.lastChild.textContent = favourite() ? t.fav_del : t.fav_add;
  } }, icon("star"), h("span", {}, favourite() ? t.fav_del : t.fav_add));

  const languages = [...new Set(editions.map((e) => e.language))];
  const table = h("div.editions", {}, editions.map((e) => edition(w, e, editionName(e, editions))));
  const filter = languages.length > 6 ? h("label.choose", {}, h("span", {}, t.language), h("select", { onchange: (e) => {
    for (const line of table.children) line.hidden = e.target.value !== "" && line.dataset.language !== e.target.value;
  } }, h("option", { value: "" }, t.all_lang), languages.map((l) => [l, languageName(l)]).sort((a, b) => a[1].localeCompare(b[1], ui)).map(([l, n]) => h("option", { value: l }, n)))) : null;

  section.replaceChildren(
    h("header.bar", {}, button("back", t.back, () => history.back())),
    h("div.hero", {}, cover(w),
      h("div", {},
        h("h1", { dir: "auto" }, w.title),
        w.original ? h("p.original", inLanguage(w.original_language), w.original) : null,
        h("p.who", { dir: "auto" }, w.author),
        h("p.facts", {}, [category(w.category), died(w), w.id].filter(Boolean).map((f) => h("span", {}, f))),
        lasting(w, "beside"),
        h("div.actions", {},
          best ? h("a.main", { href: `#/r/${id}/${best.index}` }, last ? t.cont : t.read, last || best.saved ? null : h("small", {}, megabytes(best.size))) : null,
          star,
          best ? h("button.plain", { type: "button", onclick: () => exporting(w, best) }, icon("out"), h("span", {}, t.export)) : null,
          editions.length ? h("button.plain", { type: "button", onclick: () => citing(w, (best ?? editions[0]).index, { state, save }) }, icon("cite"), h("span", {}, t.cite.cite)) : null))),
    lasting(w, "below"),
    h("div.body", {},
      w.copies.length ? h("section", {}, h("h2", {}, t.same), h("div.rows", {}, w.copies.map((c) => row(c, c.ours ? "Open Islamic Repo" : info.sources.find((s) => s.id === c.id.split(":")[0])?.name)))) : null,
      h("section", {}, h("header.line", {}, h("h2", {}, t.editions), filter), table),
      w.related.length ? h("section", {}, h("h2", {}, t.related), h("div.rows", {}, w.related.map((r) => row(r.work, (r.incoming ? t.r_by : t.r_to)[r.kind])))) : null));
  section.scrollTop = 0;
  return w.title;
}

function edition(w, e, name) {
  const act = h("div.act");
  const draw = () => act.replaceChildren(
    e.readable ? h("a.plain", { href: `#/r/${w.id}/${e.index}` }, t.read) : "",
    e.readable ? button("out", t.export, () => exporting(w, e)) : "",
    e.saved ? button("bin", t.remove, remove) : button("down", t.keep, keep));
  async function keep() {
    const bar = h("progress", { max: e.size || 1, value: 0, "aria-label": t.loading });
    act.replaceChildren(bar, button("close", t.cancel, () => call("stop", { id: w.id, edition: e.index })));
    try {
      await call("keep", { id: w.id, edition: e.index }, (done) => { bar.value = done; });
      e.saved = true;
    } catch (error) {
      report(error);
    }
    draw();
  }
  async function remove() {
    try {
      await call("remove", { id: w.id, edition: e.index });
      e.saved = false;
    } catch (error) {
      report(error);
    }
    draw();
  }
  draw();
  return h("div.edition", { "data-language": e.language },
    h("div", {},
      e.id ? h("b.eid", { dir: "ltr" }, e.id) : null,
      h("strong", {}, name, h("small", {}, megabytes(e.size))),
      e.note ? h("p", { dir: "auto" }, plainNote(e.note)) : null,
      e.ocr ? h("p.warn", {}, t.ocr) : null,
      h("details.from", {}, h("summary", {}, t.src),
        h("p", {}, e.url ? h("a", { href: e.url }, e.source_name) : e.source_name, h("span", { dir: "ltr" }, e.upstream), h("span", {}, e.license)))),
    act);
}

function exporting(w, e) {
  const dialog = $("dialog");
  const choice = { ...state.export };
  const format = (f) => h("label", {}, h("input", { type: "radio", name: "format", value: f, checked: f === choice.format, onchange: () => { choice.format = f; } }), h("span", {}, f));
  const tick = (key, label) => h("label.tick", {}, h("input", { type: "checkbox", checked: choice[key], onchange: (x) => { choice[key] = x.target.checked; } }), h("span", {}, label));
  const bar = h("progress", { max: e.size || 1, value: 0, hidden: true, "aria-label": t.loading });
  const go = h("button.main", { type: "submit" }, t.export);
  dialog.replaceChildren(h("form", { onsubmit: async (event) => {
    event.preventDefault();
    go.disabled = true;
    bar.hidden = e.saved;
    try {
      const done = await saveText({ id: w.id, edition: e.index, options: choice }, (n) => { bar.value = n; });
      dialog.close();
      if (done) toast(t.saved);
    } catch (error) {
      report(error);
    }
    go.disabled = false;
    bar.hidden = true;
  } },
    h("h2", {}, t.export), h("p", { dir: "auto" }, w.title, " · ", languageName(e.language)),
    h("div.formats", {}, ["txt", "md", "json", "csv"].map(format)),
    tick("pages", t.o_pages), tick("links", t.o_links), tick("ids", t.o_ids), bar,
    h("div.actions", {}, go, h("button.plain", { type: "button", onclick: () => { call("stop", { id: w.id, edition: e.index }); dialog.close(); } }, t.cancel))));
  dialog.showModal();
}

// ---- Settings ----

/** Brings the rest of the app in line with a changed setting. */
async function refresh(what) {
  if (what === "dress") dress();
  if (what === "names") navigation();
  if (what === "words") desk.reopen();
  if (what === "catalog") info = await call("boot");
  if (what === "opens") look = state.opens;
  if (["library", "catalog", "opens"].includes(what)) {
    query.source = state.others ? null : "oir";
    await library();
  }
}

// ---- Moving around ----

const title = (view) => ({ library: t.lib, notes: t.notes.notes, docs: t.desk.docs })[view] ?? t[view];

function navigation() {
  const link = (view, address) => h("a", { href: address, "data-to": view, title: title(view) }, icon(view), h("span", {}, title(view)));
  $("nav").replaceChildren(h("a.brand", { href: "#/", "aria-hidden": "true", tabindex: "-1" }, h("img", { src: "icon.svg", alt: "" }), h("span", {}, "isrepo")),
    link("library", "#/"), link("mine", "#/mine"), link("notes", "#/notes"), link("docs", "#/docs"), h("i.push"),
    h("button.look-button", { type: "button", title: t.theme, onclick: () => theming({ state, save, dress }) }, icon("theme"), h("span", {}, t.theme)), link("settings", "#/settings"));
}

let cameFrom = "library";
async function go() {
  if ($("dialog").open) $("dialog").close();
  if (desk.follow(location.hash)) return;
  const address = location.hash || "#/";
  const [, view = "", a] = address.split("/");
  const name = { "": "library", w: "work" }[view] ?? view;
  let said = title(name);
  try {
    if (!VIEWS.includes(name)) throw "failed";
    if (name === "mine") await mine();
    if (name === "notes") await notes($("notes"), { state, save });
    if (name === "docs") await documents($("docs"));
    if (name === "settings") settings($("settings"), a, { state, info, save, refresh });
    if (name === "work") said = await work(decodeURIComponent(a));
  } catch (error) {
    report(error);
    if (name !== "library") location.replace("#/");
    return;
  }
  for (const v of VIEWS) $(v).hidden = v !== name;
  if (name !== "work") cameFrom = name;
  desk.home(name, said, address);
  for (const link of document.querySelectorAll("[data-to]")) {
    if (link.dataset.to === cameFrom) link.setAttribute("aria-current", "page");
    else link.removeAttribute("aria-current");
  }
}

addEventListener("hashchange", go);
addEventListener("keydown", (event) => {
  // A dialog closes by itself; the page under it stays.
  if ($("dialog").open || !desk.isHome() || event.ctrlKey || event.metaKey || event.altKey) return;
  if (event.key === "/" && !/^(INPUT|SELECT|TEXTAREA)$/.test(document.activeElement.tagName)) {
    event.preventDefault();
    const focus = () => document.querySelector(".search input").focus();
    if ($("library").hidden) {
      addEventListener("hashchange", () => setTimeout(focus), { once: true });
      location.hash = "#/";
    } else focus();
  }
  if (event.key === "Escape" && document.body.dataset.view === "work") history.back();
});
addEventListener("click", (event) => {
  const link = event.target.closest("a[href^='https://']");
  if (!link) return;
  event.preventDefault();
  visit(link.href).catch(report);
});

(async () => {
  info = await call("boot");
  state = known(info.state);
  look = state.opens;
  query.source = state.others ? null : "oir";
  dress();
  const wanted = state.language ?? navigator.languages.map((l) => l.split("-")[0]).find((l) => l in MENU) ?? "en";
  await speak(wanted in MENU ? wanted : "en");
  document.body.classList.toggle("mobile", info.mobile);
  follow(() => state.theme);
  navigation();
  desk = workspace({ state, save, dress, info, pages: $("pages") });
  await library();
  if (location.hash.length < 3) {
    const last = state.recent[0];
    if (state.start === "mine") history.replaceState(null, "", "#/mine");
    if (state.start === "last" && last) {
      // The library stays behind the book, so that "back" leads there.
      history.replaceState(null, "", "#/");
      history.pushState(null, "", `#/r/${last.id}/${last.edition}`);
    }
  }
  await go();
})();
