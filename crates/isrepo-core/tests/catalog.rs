use isrepo_core::{export, parse, parse_files, ExportOptions, Filter, Format, Library, Sort};

fn library() -> Library {
    Library::open(std::env::temp_dir().join("isrepo-test-home")).unwrap()
}

#[test]
fn finds_works_in_every_script() {
    let library = library();
    let first = |q: &str| library.search(q, &Filter::default()).first().map(|w| w.id.clone());
    let bukhari = Some("oir-000023".to_owned());
    for query in
        ["sahih bukhari", "sahih buhari", "Sahîh-i Buhârî", "صحيح البخاري", "صحیح بخاری", "oir-000023"]
    {
        assert_eq!(first(query), bukhari, "{query}");
    }
    for query in ["mesnevi", "masnavi", "مثنوی", "rumi mesnevi"] {
        assert_eq!(first(query), Some("oir-000085".to_owned()), "{query}");
    }
    assert_eq!(first("no such work"), None);
}

#[test]
fn filters_and_looks_up() {
    let library = library();
    let tafsir = Filter { category: Some("tafsir".into()), ..Filter::default() };
    assert!(library.search("", &tafsir).iter().all(|w| w.category == "tafsir"));
    let everything = library.works().len() + library.elsewhere().len();
    assert_eq!(library.search("", &Filter::default()).len(), everything);
    let persian = Filter { language: Some("fa".into()), ..Filter::default() };
    assert!(library.search("", &persian).iter().all(|w| w.languages.contains(&"fa".to_owned())));
    let by = Filter { author: Some("ibn hacer".into()), ..Filter::default() };
    assert!(library.search("", &by).len() >= 8);
    let work = library.work("23").unwrap();
    assert_eq!(library.work("0256-bukhari-sahih-al-bukhari").unwrap().id, work.id);
    assert!(library.related_to(work).iter().any(|(kind, _)| *kind == "commentary_on"));
    assert!(library.work("999999").is_err());
    assert!(library.edition(work, Some(0)).is_err());
}

#[test]
fn searches_in_detail() {
    let library = library();
    let ids = |query: &str, filter: Filter| -> Vec<String> {
        library.search(query, &filter).iter().map(|w| w.id.clone()).collect()
    };
    let all = Filter::default;
    // An ID, in every way it is written.
    for id in ["11", "oir-11", "oir-000011", "٠٠٠٠١١", "0204Shafici.Umm.JK000147-ara1", "0204-shafii-al-umm"]
    {
        assert_eq!(ids(id, all())[0], "oir-000011", "{id}");
    }
    assert!(!ids("11", Filter { category: Some("hadith".into()), ..all() }).contains(&"oir-000011".into()));
    // Turkish and English spellings of a name find the same works.
    for (one, two) in
        [("gazali", "ghazali"), ("nevevi", "nawawi"), ("ibn hacer", "ibn hajar"), ("zehebi", "dhahabi")]
    {
        let by = |author: &str| ids("", Filter { author: Some(author.into()), ..all() });
        assert!(by(one).len() > 5 && by(one) == by(two), "{one}: {} {}", by(one).len(), by(two).len());
    }
    // Phrases and words left out.
    let sahih = ids("sahih", all());
    let rest = ids("sahih -bukhari", all());
    assert!(rest.len() < sahih.len() && !rest.contains(&"oir-000023".into()));
    assert!(ids("\"صحيح البخاري\"", all()).len() < ids("صحيح البخاري", all()).len());
    // Years in both calendars: Bukhari died in 256/870.
    let died = |hijri: Option<&str>, ce: Option<&str>| {
        let years = |text: Option<&str>| text.map(|t| t.parse().unwrap());
        ids("bukhari", Filter { died: years(hijri), died_ce: years(ce), ..all() })
    };
    assert!(died(Some("250-260"), None).contains(&"oir-000023".into()));
    assert!(died(None, Some("870")).contains(&"oir-000023".into()));
    assert!(!died(Some("257-"), None).contains(&"oir-000023".into()));
    let early = library.search("", &Filter { died: "-200".parse().ok(), sort: Sort::Newest, ..all() });
    assert!(early.len() > 20 && early.iter().all(|w| w.author_death_hijri.unwrap() <= 200));
    assert!(early
        .windows(2)
        .all(|w| w[0].is_ours() != w[1].is_ours() || w[0].author_death_hijri >= w[1].author_death_hijri));
    // The printed edition, several values, and raw OCR.
    assert!(
        ids("umm", Filter { imprint: Some("دار المعرفة".into()), ..all() }).contains(&"oir-000011".into())
    );
    let count = |category: &str| ids("", Filter { category: Some(category.into()), ..all() }).len();
    assert_eq!(count("hadith,rijal"), count("hadith") + count("rijal"));
    assert!(ids("", Filter { corrected: true, ..all() }).len() < ids("", all()).len());
    assert!(ids("", Filter { saved: true, ..all() }).len() < 50);
}

#[test]
fn export_keeps_credit_and_hides_links_and_ids() {
    let library = library();
    let work = library.work("23").unwrap();
    let edition = library.edition(work, None).unwrap();
    let blocks = parse("### | 1 * باب\n# - نص [1] PageV01P002\n# a %~% b\n");
    for format in Format::ALL {
        let write = |options| {
            let mut out = Vec::new();
            let source = library.source(&edition.source_id);
            export(&mut out, format, work, edition, source, &blocks, options).unwrap();
            String::from_utf8(out).unwrap()
        };
        let full = write(ExportOptions::default());
        assert!(full.contains("https://github.com/OpenITI"), "{full}");
        assert!(full.contains("oir-000023") && full.contains("0256Bukhari"), "{full}");
        let bare = write(ExportOptions { links: false, ids: false, pages: false });
        assert!(!bare.contains("://") && !bare.contains("oir-") && !bare.contains("0256"), "{bare}");
        assert!(bare.contains("OpenITI") && bare.contains("CC-BY-NC-SA-4.0"), "{bare}");
    }
}

#[test]
fn puts_our_works_first_and_finds_copies_elsewhere() {
    let library = library();
    let hits = library.search("bukhari", &Filter::default());
    let first_other = hits.iter().position(|w| !w.is_ours()).unwrap();
    assert!(first_other > 0 && hits[first_other..].iter().all(|w| !w.is_ours()));
    let only =
        |source: &str| library.search("", &Filter { source: Some(source.into()), ..Filter::default() });
    assert_eq!(only("oir").len(), library.works().len());
    assert!(only("hadith-api").iter().all(|w| w.is_ours() || w.id.starts_with("hadith-api:")));

    let bukhari = library.work("23").unwrap();
    let copies: Vec<_> = library.copies(bukhari).iter().map(|w| w.id.as_str()).collect();
    assert_eq!(copies, ["hadith-api:bukhari"]);
    // Open Islamic Repo holds all of its texts by now.
    assert_eq!(library.work("open-hadith-data:bukhari").unwrap().id, bukhari.id);
    let back = library.copies(library.work("hadith-api:bukhari").unwrap());
    assert_eq!(back[0].id, bukhari.id);

    let (work, edition) = library.edition_in(bukhari, "ar").unwrap();
    assert!(work.is_ours() && edition.source_id == "openiti");
    let (work, edition) = library.edition_in(bukhari, "tr").unwrap();
    assert_eq!((work.id.as_str(), edition.language.as_str()), ("hadith-api:bukhari", "tr"));
    assert!(library.edition_in(bukhari, "xx").is_err());

    let by_name = library.work("tur-bukhari").unwrap();
    assert_eq!(library.named_edition(by_name, "tur-bukhari").unwrap().language, "tr");
}

#[test]
fn every_work_elsewhere_is_pinned_and_known() {
    let library = library();
    for work in library.elsewhere() {
        for relation in &work.relations {
            library.work(&relation.target).unwrap();
        }
        for edition in &work.sources {
            assert!(library.source(&edition.source_id).is_some(), "{}", work.id);
            assert_eq!(edition.checksum_sha256.as_ref().map(String::len), Some(64), "{}", work.id);
            let url = edition.external_url.as_deref().unwrap();
            let commit = url.split('/').nth(5).unwrap();
            assert!(commit.len() == 40 && commit.bytes().all(|b| b.is_ascii_hexdigit()), "{url}");
        }
    }
}

#[test]
fn reads_the_files_of_other_repositories() {
    let texts = |format: &str, file: &str| -> Vec<(String, String)> {
        let blocks = parse_files(format, [file.as_bytes()]).unwrap();
        blocks.into_iter().map(|b| (b.label.unwrap_or_default(), b.text)).collect()
    };
    let pair = |a: &str, b: &str| (a.to_owned(), b.to_owned());
    assert_eq!(
        texts(
            "quran-json",
            r#"{"112":[{"chapter":112,"verse":1,"text":"a "}],"1":[{"chapter":1,"verse":1,"text":"b"}]}"#
        ),
        [
            pair("", "1. الفاتحة (Al-Faatiha)"),
            pair("1:1", "b"),
            pair("", "112. الإخلاص (Al-Ikhlaas)"),
            pair("112:1", "a")
        ]
    );
    let hadith = r#"{"metadata":{"sections":{"1":"Faith"}},"hadiths":[
        {"hadithnumber":7,"text":"one<br>two","grades":[{"name":"A","grade":"Sahih"}],"reference":{"book":1,"hadith":7}},
        {"hadithnumber":8.2,"text":"","grades":[],"reference":{"book":1,"hadith":8}}]}"#;
    assert_eq!(
        texts("hadith-json", hadith),
        [pair("", "1. Faith"), pair("7", "one two"), pair("", "A: Sahih")]
    );
    let csv = "\u{feff}\"1\",\"\u{200f} a \u{200f}b\",\"note\"\n\"2\",\"c\"\n";
    assert_eq!(texts("hadith-csv", csv), [pair("1", "a b"), pair("", "note"), pair("2", "c")]);
    let tafsir = r#"[{"surah":108,"ayah":1,"text":"x\n\ny"},{"surah":108,"ayah":2,"text":"x\n\ny"},{"surah":108,"ayah":3,"text":"z"}]"#;
    assert_eq!(
        texts("tafsir-json", tafsir),
        [pair("", "108. الكوثر (Al-Kawthar)"), pair("108:1-2", "x"), pair("", "y"), pair("108:3", "z")]
    );
    assert!(parse_files("PDF", [&b""[..]]).is_err());
}
