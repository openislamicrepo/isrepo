export interface Edition {
  source_id: string;
  role?: string | null;
  upstream_id?: string | null;
  upstream_version?: string | null;
  upstream_url?: string | null;
  type: "text" | "media";
  format: string;
  language: string;
  path?: string | null;
  external_url?: string | null;
  /** File names of an edition in several files; external_url is then their folder. */
  parts?: string[];
  size_bytes?: number | null;
  checksum_sha256?: string | null;
  license: string;
  [field: string]: unknown;
}

export interface Work {
  id: string;
  slug: string;
  title: Record<string, string>;
  author: Record<string, string>;
  aliases: string[];
  author_death_hijri?: number | null;
  author_death_ce?: number | null;
  category: string;
  original_language: string;
  languages: string[];
  relations?: { type: string; target: string }[];
  sources: Edition[];
  [field: string]: unknown;
}

export interface Source {
  id: string;
  name: string;
  url: string;
  license: string | null;
  [field: string]: unknown;
}

export interface Filter {
  /** Several values with commas between them, as in "hadith,rijal". Also for language and source. */
  category?: string;
  language?: string;
  author?: string;
  /** ID of an archive, or "oir" for everything in Open Islamic Repo. */
  source?: string;
  title?: string;
  /** Words of the printed edition a text follows: publisher, editor, place or year. */
  imprint?: string;
  /** Hijri years in which the author died: 256, "150-300", "300-" or "-150". */
  died?: number | string;
  /** The same in years of the Common Era. */
  diedCe?: number | string;
  /** Leave out works that are only there as raw OCR. */
  corrected?: boolean;
  /** Only works with a text on this computer. */
  saved?: boolean;
  sort?: "relevance" | "oldest" | "newest" | "title" | "author" | "longest";
}

/** Works matching every word of the query, best first, those in Open Islamic Repo before others. An empty query lists all works. The query may be an ID; "a phrase" in double quotes is found as it is, a -word is left out. */
export function search(query?: string, options?: Filter & { limit?: number }): Work[];
/** One work by ID ("oir-000023" or 23), slug or upstream ID. Throws if there is none. */
export function work(key: string | number): Work;
/** The archives the catalog draws on. */
export function sources(): Source[];
/** Download a text, check its SHA-256, save it and return the path. An edition in several files is saved as a folder. */
export function get(key: string | number, options?: { edition?: number; language?: string; output?: string; force?: boolean }): string;
/** Convert a text and return the result. */
export function exportText(
  key: string | number,
  format: "txt" | "md" | "json" | "csv",
  options?: { edition?: number; language?: string; links?: boolean; ids?: boolean; pages?: boolean },
): string;
/** A citation: `note` for the text or a footnote, `entry` for the bibliography. BibTeX and RIS have only an entry. */
export function cite(
  key: string | number,
  style?: "apa" | "chicago" | "mla" | "isnad" | "bibtex" | "ris",
  options?: {
    /** 23, or "1/23" for a page of a volume. */
    page?: number | string;
    /** Number of a hadith, or surah and verse as "2:255". */
    number?: number | string;
    /** Language of the names: "tr", or "ar" for Arabic script. */
    names?: string;
    edition?: number;
  },
): { note: string; entry: string };
/** Download the latest catalog. */
export function update(): { updated: boolean; version: string };
/** Path of the isr program for this computer. */
export function binary(): string;
