use isrepo_core::{export, parse, ExportOptions, Filter, Format, Library};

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
    assert_eq!(library.search("", &Filter::default()).len(), library.works().len());
    let persian = Filter { language: Some("fa".into()), ..Filter::default() };
    assert_eq!(library.search("", &persian).len(), 5);
    let by = Filter { author: Some("ibn hacer".into()), ..Filter::default() };
    assert_eq!(library.search("", &by).len(), 8);
    let work = library.work("23").unwrap();
    assert_eq!(library.work("0256-bukhari-sahih-al-bukhari").unwrap().id, work.id);
    assert_eq!(library.related_to(work)[0].0, "commentary_on");
    assert!(library.work("999999").is_err());
    assert!(library.edition(work, Some(0)).is_err());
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
