// Works as books on a shelf, as rows of a list, and as a cover.
import { h, t, died, category, groupOf, languageName, inLanguage, number } from "./lib.js";

/** The tooling follows the period: knotwork, star strapwork, Mamluk rosettes, Ottoman rumi. */
const era = (ah) => (!ah ? 4 : ah <= 400 ? 1 : ah <= 700 ? 2 : ah <= 900 ? 3 : 4);
const grain = (id) => ([...id].reduce((sum, c) => sum * 31 + c.charCodeAt(0), 7) >>> 0) % 240;
const LOOSE = new Set(["في", "على", "عن", "من", "لما", "إلى", "أو", "ما", "بن", "به", "ابن", "در", "بر"]);

/** As many whole words of a title as fit in the room. */
function shorten(title, room) {
  const words = title.split(/[([=:«]/)[0].trim().split(/\s+/);
  while (words.length > 1 && (words.join(" ").length > room || LOOSE.has(words.at(-1)))) words.pop();
  return words.join(" ").replace(/[،,\-–]+$/, "") || title;
}

const leather = (work) => ({ "--c": `var(--${groupOf(work.category)})`, "--s": `${grain(work.id)}px`, "--age": `url(book/age${(grain(work.id) % 3) + 1}.webp)` });
const about = (work) => [work.title, work.author, died(work)].filter(Boolean).join("\n");

export function spine(work) {
  const editions = Math.min(work.editions, 10);
  const height = 172 + editions * 7 + (grain(work.id) % 5) * 5;
  const width = Math.min(34 + Math.sqrt(work.size / 1e6) * 17, 112);
  const title = work.original ?? work.title;
  return h(
    `a.spine.e${era(work.ah)}${width < 52 ? ".thin" : ""}`,
    { href: `#/w/${work.id}`, title: about(work), style: { ...leather(work), "--w": `${width.toFixed(0)}px`, "--h": `${height}px` } },
    h("b", inLanguage(work.original ? work.original_language : "ar"), shorten(title, (height - 92) / 6.3)),
  );
}

export function cover(work) {
  const title = work.original ?? work.title;
  return h(
    `div.cover.e${era(work.ah)}`,
    { "aria-hidden": "true", style: leather(work) },
    h("i"),
    h("b", inLanguage(work.original_language), shorten(title, 46)),
  );
}

export function row(work, note) {
  const some = work.languages.slice(0, work.languages.length > 4 ? 3 : 4).map(languageName).join(t.comma);
  const languages = work.languages.length > 4 ? `${some} +${number(work.languages.length - 3)}` : some;
  return h(
    "a.row",
    { href: `#/w/${work.id}` },
    h(`span.back.e${era(work.ah)}`, { "aria-hidden": "true", style: leather(work) }),
    h("span.titles", {},
      note ? h("small.note", {}, note) : null,
      h("strong", { dir: "auto" }, work.title),
      h("span.who", { dir: "auto" }, [work.author, died(work)].filter(Boolean).join(t.comma))),
    work.original ? h("span.original", inLanguage(work.original_language), work.original) : null,
    h("span.facts", {}, category(work.category), h("small", {}, languages)),
  );
}
