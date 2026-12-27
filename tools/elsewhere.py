"""Builds the list of works held by other open repositories.

    python tools/elsewhere.py INDEX.json WORKDIR

INDEX.json is the index of an Open Islamic Repo release. The repositories are fetched into
WORKDIR, only the files that are listed. Every file is pinned to a commit and to a SHA-256.
Writes crates/isrepo-core/data/{elsewhere,index}.json.gz.
"""

import gzip
import hashlib
import json
import re
import subprocess
import sys
from collections import defaultdict
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DATA = ROOT / "crates/isrepo-core/data"
# Must be the same as SEPARATOR in library.rs.
SEPARATOR = b"\n\x1e\n"

INDEX = json.loads(Path(sys.argv[1]).read_text("utf-8"))
OIR = {w["id"]: w for w in INDEX}
WORK = Path(sys.argv[2])


class Repo:
    def __init__(self, name):
        self.name = name
        self.dir = WORK / name.replace("/", "_")
        if not self.dir.exists():
            url = f"https://github.com/{name}"
            subprocess.run(["git", "clone", "-q", "--depth=1", "--filter=blob:none", "--no-checkout", url, self.dir], check=True)
        self.commit = self.git("rev-parse", "HEAD").decode().strip()
        self.files = {}
        for row in self.git("ls-tree", "-r", "-z", "HEAD").split(b"\0"):
            if row:
                meta, path = row.split(b"\t", 1)
                self.files[path.decode()] = meta.split()[2].decode()

    def git(self, *args, **kwargs):
        return subprocess.run(["git", "-C", self.dir, *args], check=True, capture_output=True, **kwargs).stdout

    def fetch(self, paths):
        have = self.git("cat-file", "--batch-all-objects", "--batch-check=%(objectname)").decode().split()
        want = sorted({self.files[p] for p in paths} - set(have))
        for i in range(0, len(want), 2000):
            part = "\n".join(want[i : i + 2000]).encode()
            self.git(
                "-c", "fetch.negotiationAlgorithm=noop", "fetch", "-q", "--no-tags", "--no-write-fetch-head",
                "--filter=blob:none", "--stdin", "origin", input=part,
            )

    def read(self, path):
        return self.git("cat-file", "blob", self.files[path])

    def json(self, path):
        self.fetch([path])
        return json.loads(self.read(path))


def edition(repo, source, name, paths, fmt, language, license, note=None, version=None):
    repo.fetch(paths)
    data = SEPARATOR.join(repo.read(p) for p in paths)
    folder = paths[0].rsplit("/", 1)[0]
    page = f"blob/{repo.commit}/{paths[0]}" if len(paths) == 1 else f"tree/{repo.commit}/{folder}"
    entry = {
        "source_id": source,
        "upstream_id": name,
        "upstream_version": version or repo.commit[:7],
        "upstream_url": f"https://github.com/{repo.name}/{page}",
        "type": "text",
        "format": fmt,
        "language": language,
        "size_bytes": len(data),
        "checksum_sha256": hashlib.sha256(data).hexdigest(),
        "license": license,
        "edition_note": note,
    }
    raw = f"https://raw.githubusercontent.com/{repo.name}/{repo.commit}/"
    if len(paths) == 1:
        entry["external_url"] = raw + paths[0]
    else:
        entry["external_url"] = raw + folder + "/"
        entry["parts"] = [p.rsplit("/", 1)[1] for p in paths]
    return {k: v for k, v in entry.items() if v is not None}


def work(source, name, category, editions, same_as=None, title=None, author=None, died=(None, None), original="ar"):
    base = OIR[same_as] if same_as else None
    result = {
        "id": f"{source}:{name}",
        "slug": f"{source}-{name}",
        "title": base["title"] if base else title,
        "author": base["author"] if base else (author or {"canonical": ""}),
        "aliases": base["aliases"] if base else [],
        "author_death_hijri": base["author_death_hijri"] if base else died[0],
        "author_death_ce": base["author_death_ce"] if base else died[1],
        "category": category,
        "original_language": base["original_language"] if base else original,
        "languages": sorted({e["language"] for e in editions}),
        "sources": editions,
    }
    if base:
        result["relations"] = [{"type": "same_as", "target": same_as}]
    return result


def names(canonical, ar=None, tr=None, en=None):
    return {k: v for k, v in {"canonical": canonical, "ar": ar, "tr": tr, "en": en}.items() if v}


def quran_json():
    source, repo = "quran-json", Repo("risan/quran-json")
    tanzil = "CC-BY-3.0, Tanzil Project, tanzil.net, verbatim copies only"
    pedia = "Quranpedia.net terms, credit required"
    scripts = [
        ("tanzil/uthmani", "Hafs, Uthmani script", tanzil),
        ("tanzil/uthmani-min", "Hafs, Uthmani script, fewer signs", tanzil),
        ("tanzil/simple", "Hafs, modern spelling", tanzil),
        ("tanzil/simple-plain", "Hafs, modern spelling, plain", tanzil),
        ("tanzil/simple-min", "Hafs, modern spelling, fewer signs", tanzil),
        ("tanzil/simple-clean", "Hafs, modern spelling, no vowel signs", tanzil),
        ("quranpedia/qpc-hafs", "Hafs, King Fahd Complex", pedia),
        ("quranpedia/hafs-nastaliq", "Hafs, King Fahd Complex, Nastaliq", pedia),
        ("quranpedia/warsh", "Warsh from Nafi", pedia),
        ("quranpedia/qalun", "Qalun from Nafi", pedia),
        ("quranpedia/duri", "al-Duri from Abu Amr", pedia),
        ("quranpedia/susi", "al-Susi from Abu Amr", pedia),
        ("quranpedia/shubah", "Shuba from Asim", pedia),
        ("kemenag/quran", "Hafs, Indonesian standard mushaf", "No copyright (Kemenag, Indonesia)"),
        ("digitalkhatt/quran", "Hafs, Indo-Pak script", "MIT, DigitalKhatt"),
    ]
    arabic = []
    for path, note, license in scripts:
        name = path.replace("/quran", "").split("/")[-1]
        arabic.append(edition(repo, source, name, [f"data/{path}.json"], "quran-json", "ar", license, note))
    known = {}
    for file in ("catalogue", "supplemental"):
        for t in repo.json(f"data/quranenc/{file}.json")["translations"]:
            # Withheld by the repository itself, as incomplete.
            if t.get("availability") != "withheld":
                known[t["key"]] = t
    extra = {
        "dutch_keyzer": ("nl", "Salomo Keyzer, 1860"),
        "english_itani": ("en", "Talal Itani, ClearQuran"),
        "english_itani_allah": ("en", "Talal Itani, ClearQuran, edition with \"Allah\""),
        "english_palmer": ("en", "E. H. Palmer, 1880"),
        "english_pickthall": ("en", "Marmaduke Pickthall, 1930"),
        "english_rodwell": ("en", "J. M. Rodwell, 1861"),
        "english_sale": ("en", "George Sale, 1734"),
        "english_yusuf_ali": ("en", "Abdullah Yusuf Ali, 1934"),
        "russian_krachkovsky": ("ru", "Ignaty Krachkovsky, 1963"),
        "russian_sablukov": ("ru", "Gordy Sablukov, 1878"),
        "urdu_kanzuliman": ("ur", "Ahmed Raza Khan, Kanzul Iman, 1911"),
        "urdu_mahmudulhasan": ("ur", "Mahmud ul Hasan, 1909"),
    }
    translations = []
    for path in sorted(repo.files):
        folder, _, name = path.removesuffix(".json").rpartition("/")
        if folder == "data/quranenc" and name in known:
            t = known[name]
            license = "QuranEnc.com terms, no changes, credit and version required"
            translations.append(
                edition(repo, source, name, [path], "quran-json", t["lang"], license, t["title"], t["version"])
            )
        elif folder == "data/extra":
            language, note = extra[name]
            license = "CC-BY-ND-4.0" if "itani" in name else "Public domain"
            translations.append(edition(repo, source, name, [path], "quran-json", language, license, note))
    # Complete translations of a language come before the partial ones.
    translations.sort(key=lambda e: (e["language"], "brief" in e["upstream_id"], e["upstream_id"]))
    title = names("The Quran", "القرآن الكريم", "Kur'an-ı Kerîm", "The Quran")
    mushaf = [{"type": "same_as", "target": "oir-000137"}]
    yield work(source, "text", "quran", arabic, title=title) | {"relations": mushaf}
    title = names("The Quran, translations", "ترجمة معاني القرآن الكريم", "Kur'an-ı Kerîm meali", "The Quran, a translation")
    yield work(source, "translations", "quran", translations, title=title) | {"relations": mushaf}


def hadith_api():
    source, repo = "hadith-api", Repo("fawazahmed0/hadith-api")
    codes = {
        "Arabic": "ar", "Bengali": "bn", "English": "en", "French": "fr", "Indonesian": "id",
        "Russian": "ru", "Tamil": "ta", "Turkish": "tr", "Urdu": "ur",
    }
    books = {
        "bukhari": "oir-000023", "muslim": "oir-000025", "abudawud": "oir-000027", "tirmidhi": "oir-000031",
        "nasai": "oir-000034", "ibnmajah": "oir-000026", "malik": "oir-000004",
    }
    others = {
        "nawawi": (names("al-Arba'un al-Nawawiyya", "الأربعون النووية", "Kırk Hadis (Nevevî)", "Forty Hadith of an-Nawawi"),
                   names("Yahya ibn Sharaf al-Nawawi", "يحيى بن شرف النووي", "Nevevî"), (676, 1277)),
        "qudsi": (names("Forty Hadith Qudsi", "الأربعون القدسية", "Kırk Kudsî Hadis", "Forty Hadith Qudsi"), None, (None, None)),
        "dehlawi": (names("Forty Hadith of Shah Waliullah", "الأربعون للدهلوي", "Kırk Hadis (Dihlevî)", "Forty Hadith of Shah Waliullah Dehlawi"),
                    names("Shah Waliullah al-Dehlawi", "شاه ولي الله الدهلوي", "Şah Veliyyullah Dihlevî"), (1176, 1762)),
    }
    listed = repo.json("editions.json")
    for book, info in listed.items():
        editions = []
        for item in info["collection"]:
            # Names that end in a digit are the same text without vowel signs.
            if item["name"][-1].isdigit():
                continue
            path = f"editions/{item['name']}.min.json"
            hadiths = repo.json(path)["hadiths"]
            empty = sum(not (h["text"] or "").strip() for h in hadiths)
            # Up to one in fifty is a matter of numbering, not a gap.
            gap = f"{empty} of {len(hadiths)} hadiths have no text" if empty * 50 > len(hadiths) else None
            translator = item["author"] if item["author"] != "Unknown" else None
            editions.append(edition(
                repo, source, item["name"], [path], "hadith-json", codes[item["language"]],
                "Unlicense, as stated by the repository", ", ".join(filter(None, [translator, gap])) or None,
            ))
        editions.sort(key=lambda e: (e["language"] != "ar", e["language"]))
        if book in books:
            yield work(source, book, "hadith", editions, books[book])
        else:
            title, author, died = others[book]
            yield work(source, book, "hadith", editions, title=title, author=author, died=died)


VOCALIZED = {"darimi": "With vowel signs", "ahmad": "With vowel signs"}


def open_hadith_data():
    source, repo = "open-hadith-data", Repo("mhashim6/Open-Hadith-Data")
    books = {
        "Sahih_Al-Bukhari": ("bukhari", "oir-000023"), "Sahih_Muslim": ("muslim", "oir-000025"),
        "Sunan_Abu-Dawud": ("abu-dawud", "oir-000027"), "Sunan_Al-Tirmidhi": ("tirmidhi", "oir-000031"),
        "Sunan_Al-Nasai": ("nasai", "oir-000034"), "Sunan_Ibn-Maja": ("ibn-maja", "oir-000026"),
        "Sunan_Al-Darimi": ("darimi", "oir-000019"), "Maliks_Muwataa": ("muwatta", "oir-000004"),
        "Musnad_Ahmad_Ibn-Hanbal": ("ahmad", "oir-000018"),
    }
    for folder, (name, target) in books.items():
        paths = sorted(p for p in repo.files if p.startswith(folder + "/") and p.endswith(".csv"))
        editions = []
        for path in sorted(paths, key=lambda p: "mushakkala" not in p):
            marked = "mushakkala" in path
            editions.append(edition(
                repo, source, name + ("-vocalized" if marked else ""), [path], "hadith-csv", "ar", "ODbL-1.0",
                VOCALIZED.get(name, "With vowel signs and a commentary") if marked else "Without vowel signs",
            ))
        yield work(source, name, "hadith", editions, target)


LANGUAGES = {
    "arabic": "ar", "english": "en", "urdu": "ur", "bengali": "bn", "turkish": "tr", "russian": "ru", "persian": "fa",
    "indonesian": "id", "albanian": "sq", "japanese": "ja", "tagalog": "tl", "chinese": "zh", "assamese": "as",
    "italian": "it", "bosnian": "bs", "malayalam": "ml", "central khmer": "km", "french": "fr", "vietnamese": "vi",
    "spanish": "es", "sinhala": "si", "kurdish": "ku", "thai": "th", "telugu": "te", "uighur": "ug", "pashto": "ps",
    "azeri": "az", "fulah": "ff", "uzbek": "uz", "serbian": "sr", "tamil": "ta", "kyrgyz": "ky", "hindi": "hi",
}
# Slugs of tafsir_api by the work in Open Islamic Repo. The Arabic ones were compared with the texts there.
TAFSIRS = {
    "tabari": ("oir-000035", ["ar-tafsir-al-tabari"]),
    "kashshaf": ("oir-000071", ["al-kashshaf-al-zamakhshari"]),
    "razi": ("oir-000076", ["tafsir-al-razi"]),
    "qurtubi": ("oir-000084", ["ar-tafseer-al-qurtubi"]),
    "baydawi": ("oir-000092", ["tafsir-al-baydawi"]),
    "ibn-kathir": ("oir-000101", ["ar-tafsir-ibn-kathir", "en-tafisr-ibn-kathir", "tr-tafsir-ibne-kathir",
                                  "ur-tafseer-ibn-e-kaseer", "bn-tafseer-ibn-e-kaseer", "ru-tafsir-ibne-kahtir"]),
    "tustari": ("oir-000806", ["en-tafsir-al-tustari"]),
    "ibn-abi-hatim": ("oir-001188", ["tafsir-ibn-abi-hatim"]),
    "samarqandi": ("oir-001535", ["tafsir-al-samarqandi"]),
    "ibn-abi-zamanin": ("oir-001816", ["tafsir-ibn-abi-zamanin"]),
    "thalabi": ("oir-002059", ["ar-tafsir-al-tha-alibi"]),
    "makki": ("oir-002189", ["tafsir-makhi"]),
    "mawardi": ("oir-002295", ["tafsir-al-mawardi"]),
    "qushayri": ("oir-002491", ["en-al-qushairi-tafsir"]),
    "asbab-al-nuzul": ("oir-002504", ["en-asbab-al-nuzul-by-al-wahidi"]),
    "basit": ("oir-002506", ["al-basit"]),
    "wajiz": ("oir-002507", ["al-wajiz-wahidi"]),
    "samani": ("oir-002628", ["tafsir-al-sam-ani"]),
    "baghawi": ("oir-002767", ["ar-tafsir-al-baghawi"]),
    "ibn-atiyya": ("oir-002905", ["al-muharrar-al-wajiz-ibn-atiyyah"]),
    "ibn-al-jawzi": ("oir-003301", ["tafsir-ibn-al-jawzi"]),
    "nasafi": ("oir-004073", ["tafsir-al-nasafi"]),
    "ibn-juzayy": ("oir-004390", ["tafsir-ibn-juzay"]),
    "bahr-muhit": ("oir-004423", ["al-bahr-al-muhit"]),
    "durr-masun": ("oir-004589", ["al-dur-al-masun-lil-samin-al-halabi"]),
    "tanwir-al-miqbas": ("oir-004999", ["en-tafsir-ibn-abbas"]),
    "nashr": ("oir-005058", ["al-nashr-li-ibn-al-jazari"]),
    "thaalibi": ("oir-005291", ["ar-tafsir-al-tha-alibi-527"]),
    "ibn-adil": ("oir-005325", ["al-lubab-fi-ulum-al-kitab"]),
    "biqai": ("oir-005340", ["nazam-al-durar-al-biqa-i"]),
    "iji": ("oir-005433", ["jamia-al-bayan-aliji"]),
    "durr-manthur": ("oir-005519", ["al-durr-al-manthur"]),
    "jalalayn": ("oir-005603", ["ar-tafsir-al-jalalayn", "en-al-jalalayn", "in-tafsir-jalalayn"]),
    "abu-suud": ("oir-005856", ["tafsir-abi-al-su-ood"]),
    "shawkani": ("oir-006583", ["fath-al-qadir-al-shawkani"]),
    "alusi": ("oir-006625", ["tafsir-al-alusi"]),
    "qannawji": ("oir-006784", ["fath-al-bayan-li-al-qanuji"]),
    "qasimi": ("oir-006948", ["mahasin-al-ta-wil-al-qasimi"]),
}
MODERN = {
    "mukhtasar": (names("al-Mukhtasar fi Tafsir al-Quran", "المختصر في تفسير القرآن الكريم", "el-Muhtasar", "al-Mukhtasar, abridged explanation of the Quran"),
                  names("Tafsir Center for Quranic Studies", "مركز تفسير للدراسات القرآنية"), (None, None), None),
    "saadi": (names("Taysir al-Karim al-Rahman", "تيسير الكريم الرحمن في تفسير كلام المنان", "Teysîrü'l-Kerîmi'r-Rahmân", "Tafsir al-Sa'di"),
              names("Abd al-Rahman al-Sa'di", "عبد الرحمن السعدي", "Abdurrahman es-Sa'dî"), (1376, 1956),
              ["ar-tafsir-as-saadi", "turkish-tafsir-as-saadi-turkish", "fr-tafsir-as-saadi", "sq-saadi",
               "tafsir-as-saadi-russian", "ur-tafsir-as-saadi-urdu", "id-tafsir-as-saadi"]),
    # The repository labels this text "Tanwir al-Miqbas"; the wording is Ibn Ashur's.
    "ibn-ashur": (names("al-Tahrir wa-l-Tanwir", "التحرير والتنوير", "et-Tahrîr ve't-Tenvîr"),
                  names("Muhammad al-Tahir ibn Ashur", "محمد الطاهر ابن عاشور", "İbn Âşûr"), (1393, 1973),
                  ["ar-tafseer-tahrir-al-tanwir"]),
    "tantawi": (names("al-Tafsir al-Wasit", "التفسير الوسيط", "et-Tefsîrü'l-Vasît"),
                names("Muhammad Sayyid Tantawi", "محمد سيد طنطاوي", "Muhammed Seyyid Tantâvî"), (1431, 2010), ["ar-tafsir-al-wasit"]),
    "muyassar": (names("al-Tafsir al-Muyassar", "التفسير الميسر", "et-Tefsîrü'l-Müyesser"),
                 names("King Fahd Quran Complex", "مجمع الملك فهد لطباعة المصحف الشريف"), (None, None), ["ar-tafsir-muyassar"]),
    "adwa-al-bayan": (names("Adwa al-Bayan", "أضواء البيان في إيضاح القرآن بالقرآن", "Edvâü'l-Beyân"),
                      names("Muhammad al-Amin al-Shinqiti", "محمد الأمين الشنقيطي", "Muhammed Emîn eş-Şınkîtî"), (1393, 1974), ["adwa-al-bayan"]),
    "ibn-uthaymin": (names("Tafsir Ibn Uthaymin", "تفسير ابن عثيمين", "İbn Useymîn Tefsiri"),
                     names("Muhammad ibn Salih al-Uthaymin", "محمد بن صالح العثيمين", "İbn Useymîn"), (1421, 2001), ["tafsir-ibn-uthaymeen"]),
    "jazairi": (names("Aysar al-Tafasir", "أيسر التفاسير", "Eyserü't-Tefâsîr"),
                names("Abu Bakr Jabir al-Jazairi", "أبو بكر جابر الجزائري", "Ebû Bekir Câbir el-Cezâirî"), (1439, 2018), ["abu-bakr-jabir-al-jazairi"]),
    "qutb": (names("Fi Zilal al-Quran", "في ظلال القرآن", "Fî Zılâli'l-Kur'ân", "In the Shade of the Quran"),
             names("Sayyid Qutb", "سيد قطب", "Seyyid Kutub"), (1386, 1966), ["tafsir-fe-zalul-quran-syed-qatab"]),
    "maariful-quran": (names("Ma'ariful Qur'an", "معارف القرآن", "Maârifü'l-Kur'ân"),
                       names("Muhammad Shafi", "محمد شفيع", "Muhammed Şefî"), (1396, 1976), ["en-tafsir-maarif-ul-quran"]),
    "kashf-al-asrar": (names("Kashf al-Asrar wa Uddat al-Abrar", "كشف الأسرار وعدة الأبرار", "Keşfü'l-Esrâr"),
                       names("Rashid al-Din Maybudi", "رشيد الدين الميبدي", "Meybüdî"), (None, None), ["en-kashf-al-asrar-tafsir"]),
    # Not the same compilation as oir-004573: the texts have little in common.
    "ibn-al-qayyim": (names("Tafsir Ibn al-Qayyim, collected from his works", "تفسير ابن القيم", "İbn Kayyim Tefsiri"),
                      names("Ibn Qayyim al-Jawziyya", "ابن قيم الجوزية", "İbn Kayyim el-Cevziyye"), (751, 1350), ["tafsir-ibn-al-qayyim"]),
    "kashani": (names("Tafsir al-Kashani (Ta'wilat al-Quran)", "تأويلات القرآن", "Te'vîlâtü'l-Kur'ân"),
                names("Abd al-Razzaq al-Kashani", "عبد الرزاق الكاشاني", "Abdürrezzâk el-Kâşânî"), (None, None), ["en-kashani-tafsir"]),
    "darwish": (names("I'rab al-Quran wa Bayanuhu", "إعراب القرآن وبيانه"),
                names("Muhyi al-Din al-Darwish", "محيي الدين الدرويش"), (None, None), ["i-rab-al-quran-li-al-darwish"]),
}
# Second copies under an older name, and a file set that is not a text.
SKIPPED = {
    "tafseer-ibn-e-kaseer-urdu", "ur-tafsir-fe-zalul-quran-syed-qatab", "tafsir-bayan-ul-quran", "tafisr-fathul-majid-bn",
    "tazkirul-quran-en", "tazkiru-quran-ur", "tafsir-al-jalalayn", "ar-tafseer-al-saddi", "ru-tafseer-al-saddi",
    "ar-tafseer-tanwir-al-miqbas", "ayah-dependency-graphs", "kashf-al-asrar-tafsir",
}


def has_text(data):
    rows = json.loads(data)
    rows = rows["ayahs"] if isinstance(rows, dict) else rows
    return any((row["text"] or "").strip() for row in rows or [])


def tafsir_api():
    source, repo = "tafsir-api", Repo("spa5k/tafsir_api")
    parts = defaultdict(list)
    for path in repo.files:
        if found := re.fullmatch(r"tafsir/([^/]+)/(\d+)\.json", path):
            parts[found[1]].append((int(found[2]), path))
    listed = {e["slug"]: e for e in repo.json("tafsir/editions.json")}
    license = "MIT, as stated by the repository"

    def editions(slugs):
        result = []
        for slug in slugs:
            paths = [p for _, p in sorted(parts[slug])]
            language = LANGUAGES[listed[slug]["language_name"].lower()]
            repo.fetch(paths)
            present = sum(has_text(repo.read(p)) for p in paths)
            if not present:
                print(f"{slug} is empty, left out")
                continue
            note = None if present == 114 else f"{present} of 114 surahs"
            result.append(edition(repo, source, slug, paths, "tafsir-json", language, license, note))
        return result

    used = set(SKIPPED)
    for name, (target, slugs) in TAFSIRS.items():
        used.update(slugs)
        yield work(source, name, "tafsir", editions(slugs), target)
    for name, (title, author, died, slugs) in MODERN.items():
        if slugs is None:
            slugs = sorted((s for s in listed if s.endswith("khtasar")), key=lambda s: (not s.startswith("ar-"), s))
        used.update(slugs)
        yield work(source, name, "tafsir", editions(slugs), title=title, author=author, died=died)
    # The rest under the names the repository gives them.
    for slug, item in sorted(listed.items()):
        if slug not in used and parts[slug]:
            author = item["author_name"] if item["author_name"] != item["name"] else ""
            yield work(source, slug, "tafsir", editions([slug]), title=names(item["name"]), author=names(author) or {"canonical": ""},
                       original=LANGUAGES[item["language_name"].lower()])


def corpus_coranicum():
    source, repo = "corpus-coranicum", Repo("telota/corpus-coranicum-tei")
    license, bbaw = "CC-BY-SA-4.0", names("Corpus Coranicum, BBAW")
    items = [
        ("commentary", "quran_commentary", "TEI", "de", "ulum-al-quran", "Corpus Coranicum: chronological literary commentary", bbaw),
        ("cairo-1924", "cairo_quran", "TEI", "ar", "quran", "The Cairo edition of the Quran, 1924", names("Amiri Press, Bulaq")),
        ("variants", "quran_variants", "TEI data", "ar", "ulum-al-quran", "Corpus Coranicum: variant readings", bbaw),
        ("concordance", "quran_concordance", "TEI data", "ar", "ulum-al-quran", "Corpus Coranicum: grammatical concordance", names("Rafael Talmon")),
    ]
    for name, folder, fmt, language, category, title, author in items:
        paths = sorted(p for p in repo.files if p.startswith(f"data/{folder}/"))
        note = "With English, German and French translations" if name == "cairo-1924" else None
        e = edition(repo, source, name, paths, fmt, language, license, note)
        yield work(source, name, category, [e], title=names(title), author=author, original=language)


def openarabicpe():
    source = "openarabicpe"
    journals = [
        ("al-muqtabas", "Majallat al-Muqtabas", "مجلة المقتبس", "Muhammad Kurd Ali", "محمد كرد علي", "Cairo and Damascus, 1906-1918"),
        ("al-haqaiq", "al-Haqaiq", "الحقائق", "Abd al-Qadir al-Iskandarani", "عبد القادر الإسكندراني", "Damascus, 1910-1912"),
        ("al-ustadh", "al-Ustadh", "الأستاذ", "Abd Allah al-Nadim", "عبد الله النديم", "Cairo, 1892-1893"),
        ("al-zuhur", "al-Zuhur", "الزهور", "Antun al-Jumayyil", "أنطون الجميل", "Cairo, 1910-1913"),
        ("lughat-al-arab", "Lughat al-Arab", "لغة العرب", "Anastas Mari al-Karmali", "أنستاس ماري الكرملي", "Baghdad, 1911-1931"),
    ]
    for name, title, title_ar, editor, editor_ar, note in journals:
        repo = Repo(f"OpenArabicPE/journal_{name}")
        issues = [(int(m[1]), p) for p in repo.files if (m := re.fullmatch(r"tei/oclc_\d+-i_(\d+)\.TEIP5\.xml", p))]
        paths = [p for _, p in sorted(issues)]
        e = edition(repo, source, name, paths, "TEI", "ar", "CC-BY-SA-4.0", f"{note}, {len(paths)} issues")
        yield work(source, name, "periodicals", [e], title=names(title, title_ar), author=names(editor, editor_ar))


def perseus():
    source, repo = "perseus", Repo("cltk/arabic_text_perseus")
    license = "Free with credit: text provided by Perseus Digital Library, with funding from the U.S. Department of Education and the Max Planck Society"
    letters = "A b t v j H x d * r z s $ S D T Z E g f q k l m n h w y".split()
    paths = [p for p in repo.files if p.startswith("Lane/") and p.endswith(".xml")]

    def order(path):
        letter, number = re.fullmatch(r"_?(.?)(\d)\.xml", path.rsplit("/", 1)[1]).groups()
        # "_0" is dhal: "*" cannot be used in a file name. "_Y" is the last letter in this edition.
        return ({"": "*", "Y": "y"}.get(letter, letter) in letters and letters.index({"": "*", "Y": "y"}.get(letter, letter)), int(number))

    lane = edition(repo, source, "lane", sorted(paths, key=order), "TEI P4", "en", license, "London, 1863-1893")
    yield work(source, "lane", "lexicography", [lane], title=names("An Arabic-English Lexicon", "مد القاموس", "Lane Arapça-İngilizce Sözlüğü"),
               author=names("Edward William Lane"), died=(1293, 1876), original="en")
    salmone = edition(repo, source, "salmone", ["Salmone/opensource/salmone.xml"], "TEI P4", "en",
                      "Free with credit to Perseus Digital Library", "1889")
    yield work(source, "salmone", "lexicography", [salmone], title=names("An Advanced Learner's Arabic-English Dictionary"),
               author=names("H. Anthony Salmoné"), original="en")


SOURCES = [
    ("quran-json", "Quran JSON", "https://github.com/risan/quran-json", None, quran_json),
    ("hadith-api", "Hadith API", "https://github.com/fawazahmed0/hadith-api", "Unlicense, as stated by the repository", hadith_api),
    ("open-hadith-data", "Open Hadith Data", "https://github.com/mhashim6/Open-Hadith-Data", "ODbL-1.0", open_hadith_data),
    ("tafsir-api", "Tafsir API", "https://github.com/spa5k/tafsir_api", "MIT, as stated by the repository", tafsir_api),
    ("corpus-coranicum", "Corpus Coranicum", "https://github.com/telota/corpus-coranicum-tei", "CC-BY-SA-4.0", corpus_coranicum),
    ("openarabicpe", "Open Arabic Periodical Editions", "https://github.com/OpenArabicPE", "CC-BY-SA-4.0", openarabicpe),
    ("perseus", "Perseus Digital Library, Arabic", "https://github.com/cltk/arabic_text_perseus", None, perseus),
]


def save(name, value):
    text = json.dumps(value, ensure_ascii=False, separators=(",", ":"))
    (DATA / name).write_bytes(gzip.compress(text.encode(), 9, mtime=0))


def main():
    WORK.mkdir(parents=True, exist_ok=True)
    works, sources = [], []
    for id, name, url, license, build in SOURCES:
        found = list(build())
        works += found
        sources.append({"id": id, "name": name, "url": url, "license": license})
        print(f"{id:<18} {len(found):>4} works {sum(len(w['sources']) for w in found):>4} editions", flush=True)
    assert len({w["id"] for w in works}) == len(works)
    save("elsewhere.json.gz", {"sources": sources, "works": works})
    # Empty fields only take up room.
    drop = lambda o: {k: v for k, v in o.items() if v is not None}
    save("index.json.gz", [drop(w) | {"sources": [drop(s) for s in w["sources"]]} for w in INDEX])


main()
