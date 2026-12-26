//! The `isr` command line. The library behind it is [`isrepo_core`].

use std::ffi::OsString;
use std::fs;
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};

use clap::{Args, Parser, Subcommand};
use isrepo_core::{default_home, export, parse, Error, ExportOptions, Filter, Format, Library, Result, Work};
use serde_json::{json, Value};

/// Search, download and convert Islamic scholarly works.
#[derive(Parser)]
#[command(name = "isr", version, disable_version_flag = true, arg_required_else_help = true)]
struct Cli {
    /// Print version
    #[arg(short = 'V', short_alias = 'v', long, action = clap::ArgAction::Version)]
    version: Option<bool>,

    /// Print JSON instead of text
    #[arg(long, global = true)]
    json: bool,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Find works by title or author, in any script or spelling
    Search {
        /// Words to look for
        #[arg(required = true)]
        query: Vec<String>,
        #[command(flatten)]
        filter: FilterArgs,
        /// Show at most this many results
        #[arg(short = 'n', long, default_value_t = 20)]
        limit: usize,
    },
    /// List the works in the catalog
    List {
        #[command(flatten)]
        filter: FilterArgs,
    },
    /// Show a work, its editions and related works
    Show {
        /// Work ID (oir-000023 or 23), slug or upstream ID
        work: String,
    },
    /// Download a text and check it against its published checksum
    Get {
        /// Work ID (oir-000023 or 23), slug or upstream ID
        work: String,
        #[command(flatten)]
        output: OutputArgs,
    },
    /// Convert a text to txt, md, json or csv
    Export {
        /// Work ID (oir-000023 or 23), slug or upstream ID
        work: String,
        /// txt, md, json or csv. Taken from the name given to --output if left out
        #[arg(short, long)]
        format: Option<String>,
        #[command(flatten)]
        output: OutputArgs,
        /// Leave out links
        #[arg(long)]
        no_links: bool,
        /// Leave out work and edition IDs
        #[arg(long)]
        no_ids: bool,
        /// Mark printed page numbers in txt and md
        #[arg(long)]
        pages: bool,
    },
    /// List the archives the catalog draws on
    Sources,
    /// Download the latest catalog
    Update,
}

#[derive(Args)]
struct FilterArgs {
    /// Only this category, such as hadith, tafsir or fiqh
    #[arg(short, long)]
    category: Option<String>,
    /// Only works with an edition in this language, such as ar or fa
    #[arg(short, long)]
    language: Option<String>,
    /// Only this author
    #[arg(short, long)]
    author: Option<String>,
}

#[derive(Args)]
struct OutputArgs {
    /// Edition number, as listed by `isr show`
    #[arg(short, long)]
    edition: Option<usize>,
    /// File to write, or - for standard output [default: named after the work]
    #[arg(short, long)]
    output: Option<PathBuf>,
    /// Replace an existing file
    #[arg(long)]
    force: bool,
}

impl FilterArgs {
    fn build(self, library: &Library) -> Result<Filter> {
        if let Some(category) = &self.category {
            let mut known: Vec<&str> = library.works().iter().map(|w| w.category.as_str()).collect();
            known.sort_unstable();
            known.dedup();
            if !known.contains(&category.as_str()) {
                let known = known.join(", ");
                return Err(Error::Invalid(format!("no category \"{category}\"; there are: {known}")));
            }
        }
        Ok(Filter { category: self.category, language: self.language, author: self.author })
    }
}

/// Runs the command line and returns its exit code. The first argument is the program name.
pub fn run(args: impl IntoIterator<Item = impl Into<OsString> + Clone>) -> u8 {
    let cli = match Cli::try_parse_from(args) {
        Ok(cli) => cli,
        Err(e) => {
            let _ = e.print();
            return e.exit_code() as u8;
        }
    };
    match execute(cli) {
        Ok(()) => 0,
        // The reader of our output went away, as in `isr list | head`.
        Err(Error::Io(e)) if e.kind() == io::ErrorKind::BrokenPipe => 0,
        Err(e) => {
            eprintln!("error: {e}");
            1
        }
    }
}

fn execute(cli: Cli) -> Result<()> {
    let mut library = Library::open(default_home())?;
    let mut out = BufWriter::new(io::stdout().lock());
    let out = &mut out;
    match cli.command {
        Command::Search { query, filter, limit } => {
            let query = query.join(" ");
            let hits = library.search(&query, &filter.build(&library)?);
            let total = hits.len();
            let shown = &hits[..total.min(limit)];
            if !cli.json && total == 0 {
                return Err(Error::NotFound(format!("nothing found for \"{query}\"")));
            }
            works(out, shown, cli.json)?;
            if !cli.json && total > shown.len() {
                writeln!(out, "\n{} of {total} shown. Use -n to see more.", shown.len())?;
            }
        }
        Command::List { filter } => {
            let hits = library.search("", &filter.build(&library)?);
            works(out, &hits, cli.json)?;
        }
        Command::Show { work } => {
            let work = library.work(&work)?;
            if cli.json {
                print_json(out, &serde_json::to_value(work)?)?;
            } else {
                show(out, &library, work)?;
            }
        }
        Command::Get { work, output } => {
            let work = library.work(&work)?;
            let edition = library.edition(work, output.edition)?;
            let name = file_name(work, output.edition, &edition.format);
            let target = target(output.output, name, output.force)?;
            let data = fs::read(library.fetch(edition)?)?;
            write_target(out, target.as_deref(), &data)?;
            report(out, target.as_deref(), cli.json)?;
        }
        Command::Export { work, format, output, no_links, no_ids, pages } => {
            let work = library.work(&work)?;
            let edition = library.edition(work, output.edition)?;
            if edition.format != "mARkdown" {
                return Err(Error::Invalid(format!("{} files cannot be converted yet", edition.format)));
            }
            let format = match &format {
                Some(name) => name.parse()?,
                None => output
                    .output
                    .as_ref()
                    .and_then(|p| p.extension()?.to_str()?.parse::<Format>().ok())
                    .ok_or_else(|| Error::Invalid("choose a format: -f txt, md, json or csv".into()))?,
            };
            let name = file_name(work, output.edition, format.extension());
            let target = target(output.output, name, output.force)?;
            let text = String::from_utf8(fs::read(library.fetch(edition)?)?)
                .map_err(|_| Error::Invalid("the text is not valid UTF-8".into()))?;
            let options = ExportOptions { links: !no_links, ids: !no_ids, pages };
            let mut data = Vec::new();
            if format == Format::Csv && target.is_some() {
                // Lets spreadsheet programs recognise UTF-8.
                data.extend("\u{feff}".as_bytes());
            }
            let source = library.source(&edition.source_id);
            export(&mut data, format, work, edition, source, &parse(&text), options)?;
            write_target(out, target.as_deref(), &data)?;
            report(out, target.as_deref(), cli.json)?;
        }
        Command::Sources => {
            if cli.json {
                print_json(out, &serde_json::to_value(library.sources())?)?;
            } else {
                for source in library.sources() {
                    let count = library
                        .works()
                        .iter()
                        .flat_map(|w| &w.sources)
                        .filter(|s| s.source_id == source.id)
                        .count();
                    let license = match (&source.license, count) {
                        (Some(license), _) => license,
                        (None, 0) => "not in use yet",
                        (None, _) => "licence per edition",
                    };
                    writeln!(out, "{:<16} {}", source.id, source.name)?;
                    writeln!(out, "{:<16} {count} editions, {license}, {}", "", source.url)?;
                }
            }
        }
        Command::Update => {
            let changed = library.update()?;
            if cli.json {
                print_json(out, &json!({"updated": changed, "version": library.version()}))?;
            } else {
                let state = if changed { "Updated to" } else { "Already up to date:" };
                writeln!(out, "{state} catalog {}, {} works", library.version(), library.works().len())?;
            }
        }
    }
    out.flush()?;
    Ok(())
}

fn works(out: &mut dyn Write, works: &[&Work], as_json: bool) -> Result<()> {
    if as_json {
        return print_json(out, &serde_json::to_value(works)?);
    }
    for work in works {
        let original = work.original_title().map(|t| format!("  {t}")).unwrap_or_default();
        writeln!(out, "{}  {}{original}", work.id, work.title())?;
        writeln!(out, "            {} · {}", author(work), work.category)?;
    }
    Ok(())
}

fn author(work: &Work) -> String {
    match (work.author_death_hijri, work.author_death_ce) {
        (Some(ah), Some(ce)) => format!("{} (d. {ah}/{ce})", work.author()),
        _ => work.author().to_owned(),
    }
}

fn show(out: &mut dyn Write, library: &Library, work: &Work) -> Result<()> {
    writeln!(out, "{}\n{}\n", work.title(), author(work))?;
    for (names, label) in [(&work.title, "Title"), (&work.author, "Author")] {
        for (language, name) in names.iter().filter(|(l, _)| *l != "canonical") {
            writeln!(out, "{:<12} {name}", format!("{label} ({language})"))?;
        }
    }
    writeln!(
        out,
        "{:<12} {}\n{:<12} {}\n{:<12} {}",
        "ID", work.id, "Slug", work.slug, "Category", work.category
    )?;
    for relation in &work.relations {
        let target = library.work(&relation.target)?;
        writeln!(out, "{:<12} {} ({})", words(&relation.kind), target.title(), target.id)?;
    }
    let related = library.related_to(work);
    if !related.is_empty() {
        writeln!(out, "\nRelated works")?;
        for (kind, other) in related {
            writeln!(out, "  {}  {} is a {}", other.id, other.title(), noun(kind))?;
        }
    }
    writeln!(out, "\nEditions")?;
    for (n, edition) in work.sources.iter().enumerate() {
        let size = edition.size_bytes.map(|b| format!("{:.1} MB", b as f64 / 1e6)).unwrap_or_default();
        let id = edition.upstream_id.as_deref().unwrap_or("-");
        let role = if edition.role.as_deref() == Some("primary") { "  primary" } else { "" };
        writeln!(
            out,
            "  {:>2}  {}  {}  {}  {size}  {}{role}",
            n + 1,
            edition.source_id,
            edition.language,
            id,
            edition.license
        )?;
    }
    Ok(())
}

fn words(kind: &str) -> String {
    let text = kind.replace('_', " ");
    text[..1].to_uppercase() + &text[1..]
}

fn noun(kind: &str) -> &str {
    match kind {
        "commentary_on" => "commentary on it",
        "abridgement_of" => "abridgement of it",
        "translation_of" => "translation of it",
        "selection_from" => "selection from it",
        "based_on" => "work based on it",
        _ => "related work",
    }
}

fn file_name(work: &Work, number: Option<usize>, extension: &str) -> String {
    match number {
        Some(n) => format!("{}.e{n}.{extension}", work.slug),
        None => format!("{}.{extension}", work.slug),
    }
}

/// The file to write, or `None` for standard output. Checked before any download.
fn target(output: Option<PathBuf>, name: String, force: bool) -> Result<Option<PathBuf>> {
    let path = match output {
        Some(path) if path.as_os_str() == "-" => return Ok(None),
        Some(path) if path.is_dir() => path.join(name),
        Some(path) => path,
        None => PathBuf::from(name),
    };
    if path.exists() && !force {
        return Err(Error::Invalid(format!("{} already exists; use --force to replace it", path.display())));
    }
    Ok(Some(path))
}

fn write_target(out: &mut dyn Write, target: Option<&Path>, data: &[u8]) -> Result<()> {
    match target {
        Some(path) => fs::write(path, data)
            .map_err(|e| Error::Invalid(format!("could not write {}: {e}", path.display())))?,
        None => out.write_all(data)?,
    }
    Ok(())
}

fn report(out: &mut dyn Write, target: Option<&Path>, as_json: bool) -> Result<()> {
    match target {
        Some(path) if as_json => print_json(out, &json!({"path": path})),
        Some(path) => Ok(writeln!(out, "Saved {}", path.display())?),
        None => Ok(()),
    }
}

fn print_json(out: &mut dyn Write, value: &Value) -> Result<()> {
    serde_json::to_writer_pretty(&mut *out, value)?;
    Ok(writeln!(out)?)
}
