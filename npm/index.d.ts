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
  author_death_hijri: number | null;
  author_death_ce: number | null;
  category: string;
  original_language: string;
  languages: string[];
  relations: { type: string; target: string }[];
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
  category?: string;
  language?: string;
  author?: string;
}

/** Works matching every word of the query, best first. An empty query lists all works. */
export function search(query?: string, options?: Filter & { limit?: number }): Work[];
/** One work by ID ("oir-000023" or 23), slug or upstream ID. Throws if there is none. */
export function work(key: string | number): Work;
/** The archives the catalog draws on. */
export function sources(): Source[];
/** Download a text, check its SHA-256, save it and return the path. */
export function get(key: string | number, options?: { edition?: number; output?: string; force?: boolean }): string;
/** Convert a text and return the result. */
export function exportText(
  key: string | number,
  format: "txt" | "md" | "json" | "csv",
  options?: { edition?: number; links?: boolean; ids?: boolean; pages?: boolean },
): string;
/** Download the latest catalog. */
export function update(): { updated: boolean; version: string };
/** Path of the isr program for this computer. */
export function binary(): string;
