// Reading a text. Only the passages around the reader's place are in the page: some texts
// have a hundred thousand.
import { h, button, call, t, icon, dressText, inLanguage, marked, SIZES, megabytes, number, plain, report } from "./lib.js";
import { address, sharing } from "./share.js";

const CHUNK = 60;
const KEPT = 8;
const NEAR = 1600;

export function reader(section, { state, save, work, edition, start, query }) {
  let count = 0;
  let contents = [];
  let first = 0;
  let last = -1;
  let busy = false;
  let closed = false;
  let place = start;
  let found = null;
  let asked = "";
  const chosen = work.editions_list.find((e) => e.index === edition);
  const direction = inLanguage(chosen.language);

  const paper = h("article.paper", direction);
  const scroller = h("div.scroll", { onscroll: () => requestAnimationFrame(moved), tabindex: "0" }, paper);
  const slider = h("input.slider", {
    type: "range", min: 0, max: 0, value: 0, dir: direction.dir === "rtl" ? "rtl" : "ltr", "aria-label": t.page,
    oninput: () => tell(Number(slider.value)),
    onchange: () => show(Number(slider.value)),
  });
  const where = h("output.where");
  const list = h("div.places");
  const panel = h("aside.panel", { hidden: true }, h("header", {}, h("h2", {}, t.contents), button("close", t.close, () => side(false))), list);
  const field = h("input", { type: "search", placeholder: t.find, "aria-label": t.find, dir: "auto", enterkeyhint: "search" });
  const hits = h("span.hits");
  const finder = h("form.finder", { hidden: true, onsubmit: (e) => { e.preventDefault(); if (field.value !== asked) search(); else step(e.submitter?.value === "before" ? -1 : 1); } },
    field, hits,
    h("button.icon", { value: "before", title: t.prev, "aria-label": t.prev }, icon("before")),
    h("button.icon", { value: "after", title: t.next, "aria-label": t.next }, icon("after")),
    button("close", t.close, () => finding(false)));
  const look = h("div.look", { hidden: true });
  const bar = h("header.bar", {},
    button("back", t.back, () => history.back()),
    h("div.name", {}, h("strong", { dir: "auto" }, work.title), h("small", { dir: "auto" }, work.author)),
    button("search", t.find, () => finding(finder.hidden)),
    button("contents", t.contents, () => side(panel.hidden), { hidden: true }),
    address(work) ? button("share", t.share.share, () => sharing(work)) : null,
    button("text", t.size, () => { look.hidden = !look.hidden; }));
  const foot = h("footer.foot", {}, slider, where);
  section.replaceChildren(h("div.desk", {}, panel, h("div.page", {}, bar, finder, look, scroller, foot)));
  section.dataset.busy = "";

  const loading = h("div.loading", {}, h("p", {}, t.loading), h("progress", { max: chosen.size || 1, value: 0 }), h("span"),
    h("button.plain", { type: "button", onclick: () => { call("stop", { id: work.id, edition }); history.back(); } }, t.cancel));
  scroller.prepend(loading);
  dress();

  function dress() {
    dressText(section, state);
    look.replaceChildren(
      h("div", {}, h("span", {}, t.size),
        h("button.plain", { type: "button", "aria-label": "−", disabled: state.size === 0, onclick: () => zoom(-1) }, "−"),
        h("button.plain", { type: "button", "aria-label": "+", disabled: state.size === SIZES.length - 1, onclick: () => zoom(1) }, "+")));
  }

  async function zoom(by) {
    state.size += by;
    save();
    dress();
    await show(place);
  }

  function side(open) {
    panel.hidden = !open;
    if (!open) return;
    let now = null;
    for (const item of list.children) {
      item.removeAttribute("aria-current");
      if (Number(item.dataset.at) <= place) now = item;
    }
    now?.setAttribute("aria-current", "true");
    now?.scrollIntoView({ block: "center" });
  }

  function finding(open) {
    finder.hidden = !open;
    if (open) field.select();
    else if (found) {
      found = null;
      asked = field.value = "";
      hits.textContent = "";
      show(place);
    }
  }

  async function search() {
    asked = field.value;
    hits.textContent = "…";
    const result = await call("find", { query: asked });
    found = { ...result, now: -1 };
    if (!result.total) {
      hits.textContent = t.nohit;
      return;
    }
    // From the reader's place on, not from the start of the book.
    const next = result.places.findIndex((p) => p.at >= place);
    found.now = (next < 0 ? 0 : next) - 1;
    await step(1);
  }

  async function step(by) {
    if (!found?.places.length) return;
    found.now = (found.now + by + found.places.length) % found.places.length;
    hits.textContent = `${number(found.now + 1)} / ${number(found.total)}`;
    await show(found.places[found.now].at);
  }

  function passage(p, at, before) {
    const words = found ? (text) => marked(text, asked) : (text) => [text];
    const tag = p.k === "heading" ? `h${Math.min(p.l + 1, 5)}` : "p";
    const body = p.s
      ? p.s.map((half) => h("span", {}, words(half)))
      : words(p.t);
    const turned = p.p !== null && (p.p !== before?.p || p.v !== before?.v);
    return h(`${tag}.${p.k}${p.a ? ".aside" : ""}`, { "data-at": at, dir: p.k === "verse" ? undefined : "auto" },
      turned ? h("small.leaf", { dir: "ltr" }, p.v ? `${p.v}/${p.p}` : `${p.p}`) : null,
      p.n ? h("small.label", { dir: "ltr" }, p.n) : null,
      body);
  }

  async function chunk(index) {
    const from = index * CHUNK;
    // One more before, to know whether the page turns at the first passage.
    const lead = Math.min(from, 1);
    const got = await call("passages", { from: from - lead, count: CHUNK + lead });
    return h("div.chunk", { "data-chunk": index }, got.slice(lead).map((p, i) => passage(p, from + i, got[i + lead - 1])));
  }

  async function show(at) {
    at = Math.max(0, Math.min(at, count - 1));
    while (busy) await new Promise(requestAnimationFrame);
    busy = true;
    try {
      const middle = Math.floor(at / CHUNK);
      first = Math.max(0, middle - 1);
      last = Math.min(Math.floor((count - 1) / CHUNK), middle + 1);
      const chunks = await Promise.all(Array.from({ length: last - first + 1 }, (_, i) => chunk(first + i)));
      if (closed) return;
      paper.replaceChildren(...chunks);
      const target = paper.querySelector(`[data-at="${at}"]`);
      scroller.scrollTop = at === 0 ? 0 : target.getBoundingClientRect().top - scroller.getBoundingClientRect().top + scroller.scrollTop - 28;
      place = at;
      tell(at);
    } finally {
      busy = false;
    }
    moved();
  }

  function tell(at) {
    slider.value = at;
    let title = "";
    for (const c of contents) {
      if (c.at > at) break;
      title = c.text;
    }
    where.replaceChildren(h("span", { dir: "auto" }, title), h("span", {}, `${number(Math.round((at / Math.max(count - 1, 1)) * 100))}%`));
  }

  async function moved() {
    if (busy || closed || !count) return;
    const top = scroller.getBoundingClientRect().top + 60;
    for (const box of paper.children) {
      if (box.getBoundingClientRect().bottom < top) continue;
      for (const item of box.children) {
        if (item.getBoundingClientRect().bottom < top) continue;
        place = Number(item.dataset.at);
        break;
      }
      break;
    }
    if (document.activeElement !== slider) tell(place);
    save({ id: work.id, edition, at: place, of: count });
    const below = scroller.scrollHeight - scroller.scrollTop - scroller.clientHeight;
    if (below < NEAR && (last + 1) * CHUNK < count) await grow(1);
    else if (scroller.scrollTop < NEAR && first > 0) await grow(-1);
  }

  async function grow(by) {
    busy = true;
    try {
      const box = await chunk(by > 0 ? last + 1 : first - 1);
      if (closed) return;
      if (by > 0) {
        paper.append(box);
        last += 1;
        if (last - first >= KEPT) {
          const height = paper.firstChild.getBoundingClientRect().height;
          paper.firstChild.remove();
          scroller.scrollTop -= height;
          first += 1;
        }
      } else {
        paper.prepend(box);
        scroller.scrollTop += box.getBoundingClientRect().height;
        first -= 1;
        if (last - first >= KEPT) {
          paper.lastChild.remove();
          last -= 1;
        }
      }
    } finally {
      busy = false;
    }
    requestAnimationFrame(moved);
  }

  (async () => {
    try {
      const [, bar2, part] = loading.children;
      const got = await call("open", { id: work.id, edition }, (done) => {
        bar2.value = done;
        part.textContent = `${megabytes(done)} / ${megabytes(chosen.size)}`;
      });
      if (closed) return;
      count = got.passages;
      contents = got.contents;
      slider.max = count - 1;
      bar.children[3].hidden = !contents.length;
      const lowest = Math.min(...contents.map((c) => c.level));
      list.append(...contents.map((c) =>
        h("button", { type: "button", dir: "auto", lang: chosen.language, "data-at": c.at, style: { "--deep": Math.min(c.level - lowest, 4) },
          onclick: () => { show(c.at); if (innerWidth < 1000) side(false); } }, c.text)));
      loading.remove();
      delete section.dataset.busy;
      await show(start);
      scroller.focus({ preventScroll: true });
      if (query) {
        field.value = query;
        finding(true);
        await search();
      }
    } catch (error) {
      if (closed) return;
      report(error);
      history.back();
    }
  })();

  return {
    close() { closed = true; },
    key(event) {
      if ((event.ctrlKey || event.metaKey) && event.key === "f") {
        event.preventDefault();
        finding(true);
      } else if (event.key === "Escape") {
        if (!finder.hidden) finding(false);
        else if (!look.hidden) look.hidden = true;
        else if (!panel.hidden) side(false);
        else history.back();
      }
    },
  };
}
