//! The isrepo app. [`App`] answers the page in `ui/`; [`serve`] shows that page in a window of the
//! browser that is already on the computer. The installers in `desktop/` use the same [`App`].

mod net;
mod server;
pub mod shortcut;
mod text;
mod view;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};

use isrepo_core::{export as write_text, Edition, ExportOptions, Filter, Format, Library, Sort, Work, Years};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use net::Failure;
pub use server::{serve, Window};
use text::Text;

/// The files of the page.
pub static PAGE: include_dir::Dir = include_dir::include_dir!("$CARGO_MANIFEST_DIR/ui");

/// The error is the name of a sentence that the page shows.
pub type Answer<T> = Result<T, &'static str>;

/// Gets the bytes downloaded so far.
pub type Progress<'a> = &'a (dyn Fn(u64) + Sync);

const FAILED: &str = "failed";

/// Stands in for a century on the shelf of works held by other repositories.
const ELSEWHERE: i32 = 0;

impl From<Failure> for &'static str {
    fn from(failure: Failure) -> Self {
        match failure {
            Failure::Offline => "offline",
            Failure::Cancelled => "cancelled",
            Failure::Other => FAILED,
        }
    }
}

/// An open library with what the reader has on the screen.
pub struct App {
    /// Lives as long as the program. A newer catalog takes its place, and the old one stays for what
    /// is still being read.
    library: RwLock<&'static Library>,
    /// Where the reader's shelf, places and settings are kept.
    state: PathBuf,
    mobile: bool,
    text: Mutex<Option<Arc<Text>>>,
    /// The last list of works, so the next page of it does not search again.
    list: Mutex<Option<(Query, Vec<&'static Work>)>>,
    downloads: Mutex<HashMap<String, Arc<AtomicBool>>>,
}

#[derive(Deserialize, Clone, PartialEq, Default)]
struct Query {
    #[serde(default)]
    text: String,
    category: Option<Vec<String>>,
    language: Option<String>,
    source: Option<String>,
    century: Option<i32>,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    author: Option<String>,
    #[serde(default)]
    imprint: Option<String>,
    /// The years are those of the Common Era.
    #[serde(default)]
    ce: bool,
    #[serde(default)]
    from: Option<i32>,
    #[serde(default)]
    to: Option<i32>,
    #[serde(default)]
    corrected: bool,
    #[serde(default)]
    saved: bool,
    #[serde(default)]
    sort: Option<String>,
}

impl Query {
    fn run(&self, library: &'static Library) -> Vec<&'static Work> {
        let years = Some(Years { from: self.from, to: self.to }).filter(|y| *y != Years::default());
        let sort = self.sort.as_deref().and_then(|s| s.parse().ok()).unwrap_or_default();
        let filter = Filter {
            category: None,
            language: self.language.clone(),
            author: self.author.clone(),
            source: self.source.clone(),
            title: self.title.clone(),
            imprint: self.imprint.clone(),
            died: years.filter(|_| !self.ce),
            died_ce: years.filter(|_| self.ce),
            corrected: self.corrected,
            saved: self.saved,
            sort,
        };
        let mut works = library.search(&self.text, &filter);
        works.retain(|w| {
            self.category.as_ref().is_none_or(|c| c.contains(&w.category))
                && self.century.is_none_or(|c| match c {
                    ELSEWHERE => !w.is_ours(),
                    _ => w.is_ours() && view::century(w) == Some(c),
                })
        });
        if self.text.trim().is_empty() && sort == Sort::Relevance {
            // A shelf stands by subject, a list by year.
            let shelf = self.century.is_some();
            works.sort_by_key(|w| {
                let subject = if shelf { view::subject(w) } else { 0 };
                (!w.is_ours(), subject, w.author_death_hijri.unwrap_or(i32::MAX))
            });
        }
        works
    }
}

#[derive(Deserialize)]
struct WorksArgs {
    query: Query,
    from: usize,
    count: usize,
    ui: String,
}

#[derive(Deserialize)]
struct Chosen {
    id: String,
    edition: usize,
}

#[derive(Deserialize)]
struct Options {
    format: String,
    links: bool,
    ids: bool,
    pages: bool,
}

#[derive(Deserialize)]
struct ExportArgs {
    id: String,
    edition: usize,
    options: Options,
}

fn read<T: DeserializeOwned>(args: Value) -> Answer<T> {
    serde_json::from_value(args).map_err(|_| FAILED)
}

fn give(value: impl Serialize) -> Answer<Value> {
    serde_json::to_value(value).map_err(|_| FAILED)
}

fn word(args: &Value, name: &str) -> Answer<String> {
    args[name].as_str().map(str::to_owned).ok_or(FAILED)
}

impl App {
    /// `home` holds the catalog and the texts, `state` is the file for the reader's own things.
    pub fn open(home: PathBuf, state: PathBuf, mobile: bool) -> isrepo_core::Result<App> {
        let library = Box::leak(Box::new(Library::open(home)?));
        Ok(App {
            library: RwLock::new(library),
            state,
            mobile,
            text: Mutex::default(),
            list: Mutex::default(),
            downloads: Mutex::default(),
        })
    }

    /// The app of this computer. It shares its texts with the command line.
    pub fn of_this_computer() -> isrepo_core::Result<App> {
        let home = isrepo_core::default_home();
        let own = std::env::var_os("ISREPO_HOME").is_some();
        let folder = dirs::config_dir().filter(|_| !own).map_or_else(|| home.clone(), |d| d.join("isrepo"));
        App::open(home, folder.join("app.json"), false)
    }

    fn library(&self) -> &'static Library {
        *self.library.read().unwrap_or_else(|broken| broken.into_inner())
    }

    /// Answers a command of the page.
    pub fn call(&self, command: &str, args: Value, progress: Progress) -> Answer<Value> {
        match command {
            "boot" => self.boot(),
            "save_state" => self.save_state(&args["state"]),
            "works" => self.works(read(args)?),
            "centuries" => self.centuries(read(args["query"].clone())?),
            "work" => {
                let work = self.library().work(&word(&args, "id")?).map_err(|_| FAILED)?;
                give(view::details(self.library(), work, &word(&args, "ui")?))
            }
            "rows" => {
                let (ids, ui): (Vec<String>, _) = (read(args["ids"].clone())?, word(&args, "ui")?);
                let works = ids.iter().filter_map(|id| self.library().work(id).ok());
                give(works.map(|w| view::row(w, &ui)).collect::<Vec<_>>())
            }
            "keep" => {
                let Chosen { id, edition } = read(args)?;
                let (_, chosen) = self.edition(&id, edition)?;
                self.bring(&format!("{id}/{edition}"), chosen, progress).map(|()| Value::Null)
            }
            "stop" => {
                let Chosen { id, edition } = read(args)?;
                let downloads = self.downloads.lock().map_err(|_| FAILED)?;
                if let Some(stop) = downloads.get(&format!("{id}/{edition}")) {
                    stop.store(true, Ordering::Relaxed);
                }
                Ok(Value::Null)
            }
            "open" => {
                let Chosen { id, edition } = read(args)?;
                let text = self.open_text(&id, edition, progress)?;
                Ok(json!({ "passages": text.blocks.len(), "contents": text.contents() }))
            }
            "passages" => {
                let (from, count) = (read(args["from"].clone())?, read(args["count"].clone())?);
                give(self.current()?.passages(from, count))
            }
            "find" => give(self.current()?.find(&word(&args, "query")?)),
            "shelf" => self.shelf(),
            "remove" => {
                let Chosen { id, edition } = read(args)?;
                let (_, chosen) = self.edition(&id, edition)?;
                let file = net::file(self.library().home(), chosen).ok_or(FAILED)?;
                if file.exists() {
                    fs::remove_file(file).map_err(|_| FAILED)?;
                }
                Ok(Value::Null)
            }
            "clear" => self.clear(),
            "folder" => {
                let folder = self.library().home();
                fs::create_dir_all(folder).map_err(|_| FAILED)?;
                open::that_detached(folder).map(|()| Value::Null).map_err(|_| FAILED)
            }
            "update" => self.update(),
            "shortcuts" => Ok(self.shortcuts()),
            "shortcut" => {
                let place = shortcut::Place::from_name(&word(&args, "place")?).ok_or(FAILED)?;
                if args["on"] == true {
                    shortcut::add(place, self.library().home()).map_err(|_| "unwritable")?;
                } else {
                    shortcut::remove(place).map_err(|_| "unwritable")?;
                }
                Ok(self.shortcuts())
            }
            _ => Err(FAILED),
        }
    }

    /// Whether there is a shortcut in each place; `null` where there cannot be one.
    fn shortcuts(&self) -> Value {
        let known = |place| if self.mobile { None } else { shortcut::exists(place) };
        json!({ "desktop": known(shortcut::Place::Desktop), "menu": known(shortcut::Place::Menu) })
    }

    /// Fetches the latest catalog and uses it from now on.
    fn update(&self) -> Answer<Value> {
        let mut fresh = Library::open(self.library().home()).map_err(|_| FAILED)?;
        let updated = fresh.update().map_err(|error| match error {
            isrepo_core::Error::Network(_) => "offline",
            _ => FAILED,
        })?;
        let version = fresh.version().to_owned();
        if updated {
            *self.library.write().map_err(|_| FAILED)? = Box::leak(Box::new(fresh));
            *self.list.lock().map_err(|_| FAILED)? = None;
        }
        Ok(json!({ "updated": updated, "version": version }))
    }

    /// Takes every downloaded text off this device.
    fn clear(&self) -> Answer<Value> {
        let files = fs::read_dir(self.library().home().join("files")).into_iter().flatten().flatten();
        for file in files.filter(|f| f.file_type().is_ok_and(|t| t.is_file())) {
            fs::remove_file(file.path()).map_err(|_| FAILED)?;
        }
        Ok(Value::Null)
    }

    fn boot(&self) -> Answer<Value> {
        let library = self.library();
        let state = fs::read(&self.state).ok().and_then(|data| serde_json::from_slice::<Value>(&data).ok());
        let mut languages: BTreeMap<&str, usize> = BTreeMap::new();
        for language in library.works().iter().chain(library.elsewhere()).flat_map(|w| &w.languages) {
            *languages.entry(language).or_default() += 1;
        }
        Ok(json!({
            "version": env!("CARGO_PKG_VERSION"),
            "catalog": library.version(),
            "works": library.works().len(),
            "elsewhere": library.elsewhere().len(),
            "mobile": self.mobile,
            "folder": library.home(),
            "sources": view::in_use(library),
            "languages": languages,
            "state": state,
        }))
    }

    fn save_state(&self, state: &Value) -> Answer<Value> {
        let folder = self.state.parent().ok_or(FAILED)?;
        let part = self.state.with_extension("part");
        fs::create_dir_all(folder)
            .and_then(|()| fs::write(&part, state.to_string()))
            .and_then(|()| fs::rename(&part, &self.state))
            .map(|()| Value::Null)
            .map_err(|_| FAILED)
    }

    fn works(&self, WorksArgs { query, from, count, ui }: WorksArgs) -> Answer<Value> {
        let mut list = self.list.lock().map_err(|_| FAILED)?;
        if list.as_ref().is_none_or(|(last, _)| *last != query || (query.saved && from == 0)) {
            let found = query.run(self.library());
            *list = Some((query, found));
        }
        let found = list.as_ref().map(|(_, works)| works.as_slice()).unwrap_or_default();
        let rows: Vec<_> = found.iter().skip(from).take(count).map(|w| view::row(w, &ui)).collect();
        // Works in Open Islamic Repo itself come first.
        let ours = found.iter().filter(|w| w.is_ours()).count();
        Ok(json!({ "total": found.len(), "ours": ours, "rows": rows }))
    }

    /// The number of works per century, for the shelves.
    fn centuries(&self, query: Query) -> Answer<Value> {
        let mut count: BTreeMap<i32, usize> = BTreeMap::new();
        for work in query.run(self.library()) {
            let century = if work.is_ours() { view::century(work) } else { Some(ELSEWHERE) };
            if let Some(century) = century {
                *count.entry(century).or_default() += 1;
            }
        }
        give(count)
    }

    fn edition(&self, work: &str, index: usize) -> Answer<(&'static Work, &'static Edition)> {
        let work = self.library().work(work).map_err(|_| FAILED)?;
        Ok((work, work.sources.get(index).ok_or(FAILED)?))
    }

    fn bring(&self, key: &str, edition: &Edition, progress: Progress) -> Answer<()> {
        let stop = Arc::new(AtomicBool::new(false));
        self.downloads.lock().map_err(|_| FAILED)?.insert(key.to_owned(), stop.clone());
        let result = net::download(self.library().home(), edition, &stop, progress);
        self.downloads.lock().map_err(|_| FAILED)?.remove(key);
        result.map_err(Into::into)
    }

    /// Downloads a text if needed and opens it for reading.
    fn open_text(&self, id: &str, edition: usize, progress: Progress) -> Answer<Arc<Text>> {
        let key = format!("{id}/{edition}");
        if let Some(open) = self.text.lock().map_err(|_| FAILED)?.as_ref().filter(|t| t.key == key) {
            return Ok(open.clone());
        }
        let (_, chosen) = self.edition(id, edition)?;
        self.bring(&key, chosen, progress)?;
        let blocks = self.library().read(chosen).map_err(|_| "unreadable")?;
        let text = Arc::new(Text::new(key, blocks));
        *self.text.lock().map_err(|_| FAILED)? = Some(text.clone());
        Ok(text)
    }

    fn current(&self) -> Answer<Arc<Text>> {
        self.text.lock().map_err(|_| FAILED)?.clone().ok_or(FAILED)
    }

    /// The editions on this device and the room they take.
    fn shelf(&self) -> Answer<Value> {
        let folder = fs::read_dir(self.library().home().join("files")).into_iter().flatten().flatten();
        let files: HashSet<String> = folder.filter_map(|f| f.file_name().into_string().ok()).collect();
        let mut bytes = 0;
        let mut editions = Vec::new();
        for work in self.library().works().iter().chain(self.library().elsewhere()) {
            for (index, edition) in work.sources.iter().enumerate() {
                if edition.checksum_sha256.as_ref().is_some_and(|sum| files.contains(sum)) {
                    bytes += edition.size_bytes.unwrap_or_default();
                    editions.push(json!({ "id": work.id, "edition": index }));
                }
            }
        }
        Ok(json!({ "bytes": bytes, "editions": editions }))
    }

    /// Converts an edition and returns a name for the file and its content.
    pub fn export(&self, args: Value, progress: Progress) -> Answer<(String, Vec<u8>)> {
        // The reader's own things, to keep or to take to another device.
        if args["backup"] == true {
            let state = fs::read(&self.state).map_err(|_| FAILED)?;
            return Ok(("isrepo-backup.json".into(), state));
        }
        let ExportArgs { id, edition, options } = read(args)?;
        let format: Format = options.format.parse().map_err(|_| FAILED)?;
        let text = self.open_text(&id, edition, progress)?;
        let (work, chosen) = self.edition(&id, edition)?;
        let mut data = Vec::new();
        if format == Format::Csv {
            // Lets spreadsheet programs recognise UTF-8.
            data.extend("\u{feff}".as_bytes());
        }
        let source = self.library().source(&chosen.source_id);
        let options = ExportOptions { links: options.links, ids: options.ids, pages: options.pages };
        write_text(&mut data, format, work, chosen, source, &text.blocks, options).map_err(|_| FAILED)?;
        let language =
            if chosen.language == work.original_language { "" } else { &format!(".{}", chosen.language) };
        Ok((format!("{}{language}.{}", work.slug, format.extension()), data))
    }
}
