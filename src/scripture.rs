use crate::core::{Content, Cue, Item};
use std::collections::{BTreeMap, HashMap};
use std::sync::OnceLock;

const TRANSLATION: &str = "WEBP";
const VERSES: &str = include_str!("../assets/scripture/engwebp_vpl.txt");

struct Book {
    code: &'static str,
    name: &'static str,
    aliases: &'static [&'static str],
}

const BOOKS: &[Book] = &[
    book("GEN", "Genesis", &["ge", "gn"]),
    book("EXO", "Exodus", &["ex", "exod"]),
    book("LEV", "Leviticus", &["le", "lv"]),
    book("NUM", "Numbers", &["nu", "nm", "nb"]),
    book("DEU", "Deuteronomy", &["de", "deut", "dt"]),
    book("JOS", "Joshua", &["josh"]),
    book("JDG", "Judges", &["judg", "jg", "jdgs"]),
    book("RUT", "Ruth", &["ru", "rth"]),
    book("1SA", "1 Samuel", &["1sam", "1sm"]),
    book("2SA", "2 Samuel", &["2sam", "2sm"]),
    book("1KI", "1 Kings", &["1kin", "1kgs"]),
    book("2KI", "2 Kings", &["2kin", "2kgs"]),
    book("1CH", "1 Chronicles", &["1chron", "1chr"]),
    book("2CH", "2 Chronicles", &["2chron", "2chr"]),
    book("EZR", "Ezra", &[]),
    book("NEH", "Nehemiah", &["ne"]),
    book("EST", "Esther", &["es", "esth"]),
    book("JOB", "Job", &["jb"]),
    book("PSA", "Psalm", &["ps", "pss", "psalm", "psalms"]),
    book("PRO", "Proverbs", &["pr", "prov", "prv"]),
    book("ECC", "Ecclesiastes", &["ec", "eccl", "qoh"]),
    book(
        "SOL",
        "Song of Solomon",
        &["song", "sos", "songofsongs", "ss", "canticles", "cant"],
    ),
    book("ISA", "Isaiah", &["is"]),
    book("JER", "Jeremiah", &["je", "jr"]),
    book("LAM", "Lamentations", &["la"]),
    book("EZE", "Ezekiel", &["ez", "ezek"]),
    book("DAN", "Daniel", &["da", "dn"]),
    book("HOS", "Hosea", &["ho"]),
    book("JOE", "Joel", &["jl"]),
    book("AMO", "Amos", &["am"]),
    book("OBA", "Obadiah", &["ob", "obad"]),
    book("JON", "Jonah", &["jnh"]),
    book("MIC", "Micah", &["mi"]),
    book("NAH", "Nahum", &["na"]),
    book("HAB", "Habakkuk", &["hb"]),
    book("ZEP", "Zephaniah", &["zeph"]),
    book("HAG", "Haggai", &["hg"]),
    book("ZEC", "Zechariah", &["zech", "zc"]),
    book("MAL", "Malachi", &["ml"]),
    book("MAT", "Matthew", &["matt", "mt"]),
    book("MAR", "Mark", &["mk", "mrk", "mr"]),
    book("LUK", "Luke", &["lk", "lu"]),
    book("JOH", "John", &["jn", "jhn"]),
    book("ACT", "Acts", &["ac", "acts", "actsoftheapostles"]),
    book("ROM", "Romans", &["ro", "rm"]),
    book("1CO", "1 Corinthians", &["1cor"]),
    book("2CO", "2 Corinthians", &["2cor"]),
    book("GAL", "Galatians", &["ga"]),
    book("EPH", "Ephesians", &["ep"]),
    book("PHI", "Philippians", &["php", "phil", "pp"]),
    book("COL", "Colossians", &["co"]),
    book("1TH", "1 Thessalonians", &["1thes", "1thess", "1ts"]),
    book("2TH", "2 Thessalonians", &["2thes", "2thess", "2ts"]),
    book("1TI", "1 Timothy", &["1tim", "1tm"]),
    book("2TI", "2 Timothy", &["2tim", "2tm"]),
    book("TIT", "Titus", &["ti"]),
    book("PHM", "Philemon", &["philem", "phlm", "pm"]),
    book("HEB", "Hebrews", &[]),
    book("JAM", "James", &["jas", "jm"]),
    book("1PE", "1 Peter", &["1pt", "1pet"]),
    book("2PE", "2 Peter", &["2pt", "2pet"]),
    book("1JO", "1 John", &["1jn", "1jhn"]),
    book("2JO", "2 John", &["2jn", "2jhn"]),
    book("3JO", "3 John", &["3jn", "3jhn"]),
    book("JUD", "Jude", &[]),
    book("REV", "Revelation", &["re", "rv", "apocalypse"]),
];

const fn book(code: &'static str, name: &'static str, aliases: &'static [&'static str]) -> Book {
    Book {
        code,
        name,
        aliases,
    }
}

type Verses = BTreeMap<u16, &'static str>;
type Chapters = BTreeMap<u16, Verses>;
type Library = HashMap<&'static str, Chapters>;

fn library() -> &'static Library {
    static LIBRARY: OnceLock<Library> = OnceLock::new();
    LIBRARY.get_or_init(|| {
        let mut library = Library::new();
        for line in VERSES.lines() {
            let mut fields = line.splitn(3, ' ');
            let code = fields.next().expect("Scripture book code");
            let reference = fields.next().expect("Scripture chapter and verse");
            let text = fields.next().expect("Scripture verse text");
            let (chapter, verse) = reference
                .split_once(':')
                .expect("Scripture reference separator");
            library
                .entry(code)
                .or_default()
                .entry(chapter.parse().expect("Scripture chapter number"))
                .or_default()
                .insert(verse.parse().expect("Scripture verse number"), text);
        }
        library
    })
}

/// Find a Bible reference without network access. Each nonempty verse is its own cue.
pub fn lookup(input: &str) -> Result<Item, String> {
    let input = input.trim();
    let book_end = input
        .rfind(|c: char| c.is_ascii_alphabetic())
        .map(|index| index + 1)
        .ok_or_else(reference_help)?;
    let (book_name, reference) = input.split_at(book_end);
    let book_key = normalize_book(book_name);
    let book = BOOKS
        .iter()
        .find(|book| {
            book.code.eq_ignore_ascii_case(&book_key)
                || normalize_book(book.name) == book_key
                || book.aliases.contains(&book_key.as_str())
        })
        .ok_or_else(|| format!("Unknown Bible book: {book_name}."))?;
    let chapters = library().get(book.code).expect("Bundled Scripture book");
    let reference = reference.trim_start_matches(|c: char| c.is_whitespace() || c == '.');
    let span = parse_reference(reference, chapters)?;
    let mut cues = Vec::new();
    for chapter in span.start_chapter..=span.end_chapter {
        let verses = &chapters[&chapter];
        let first = if chapter == span.start_chapter {
            span.first
        } else {
            1
        };
        let last = if chapter == span.end_chapter {
            span.last
        } else {
            u16::MAX
        };
        for (verse, text) in verses
            .range(first..=last)
            .filter(|(_, text)| !text.is_empty())
        {
            let label = format!("{} {chapter}:{verse}", book.name);
            cues.push(Cue {
                content: Content::Text {
                    text: (*text).into(),
                    reference: Some(format!("{label} · {TRANSLATION}")),
                },
                label,
            });
            if cues.len() > 200 {
                return Err("Look up 200 verses or fewer at a time.".into());
            }
        }
    }
    if cues.is_empty() {
        return Err(format!(
            "{} is omitted in the bundled {TRANSLATION} edition.",
            span.label(book)
        ));
    }
    Ok(Item {
        title: span.label(book),
        cues,
        original: None,
        credits: Vec::new(),
        chords: Vec::new(),
    })
}

struct Span {
    start_chapter: u16,
    end_chapter: u16,
    first: u16,
    last: u16,
    whole_chapter: bool,
}

impl Span {
    fn label(&self, book: &Book) -> String {
        let start = self.start_chapter;
        let end = self.end_chapter;
        let first = self.first;
        let last = self.last;
        let range = match (self.whole_chapter, start == end, first == last) {
            (true, _, _) => start.to_string(),
            (_, true, true) => format!("{start}:{first}"),
            (_, true, false) => format!("{start}:{first}–{last}"),
            _ => format!("{start}:{first}–{end}:{last}"),
        };
        format!("{} {range}", book.name)
    }
}

fn parse_reference(reference: &str, chapters: &Chapters) -> Result<Span, String> {
    let ((start_chapter, first), end) = if let Some((chapter, range)) = reference.split_once(':') {
        let chapter = number(chapter)?;
        ((chapter, start_verse(range)?), end_verse(chapter, range)?)
    } else if chapters.len() == 1 && !reference.is_empty() {
        ((1, start_verse(reference)?), end_verse(1, reference)?)
    } else {
        let chapter = number(reference)?;
        let verses = chapters
            .get(&chapter)
            .ok_or_else(|| missing_chapter(chapter))?;
        return Ok(Span {
            start_chapter: chapter,
            end_chapter: chapter,
            first: *verses
                .first_key_value()
                .expect("Bundled chapter has verses")
                .0,
            last: *verses
                .last_key_value()
                .expect("Bundled chapter has verses")
                .0,
            whole_chapter: true,
        });
    };
    let (end_chapter, last) = end.unwrap_or((start_chapter, first));
    if (start_chapter, first) > (end_chapter, last) {
        return Err("Enter the earlier verse first.".into());
    }
    for (chapter, verse) in [(start_chapter, first), (end_chapter, last)] {
        let verses = chapters
            .get(&chapter)
            .ok_or_else(|| missing_chapter(chapter))?;
        if !verses.contains_key(&verse) {
            return Err(format!("Chapter {chapter} has no verse {verse}."));
        }
    }
    Ok(Span {
        start_chapter,
        end_chapter,
        first,
        last,
        whole_chapter: false,
    })
}

fn start_verse(range: &str) -> Result<u16, String> {
    number(range.split(['-', '–', '—']).next().unwrap_or(""))
}

fn end_verse(chapter: u16, range: &str) -> Result<Option<(u16, u16)>, String> {
    range
        .split_once(['-', '–', '—'])
        .map(|(_, end)| match end.split_once(':') {
            Some((chapter, verse)) => Ok((number(chapter)?, number(verse)?)),
            None => Ok((chapter, number(end)?)),
        })
        .transpose()
}

fn number(input: &str) -> Result<u16, String> {
    input
        .trim()
        .parse::<u16>()
        .ok()
        .filter(|number| *number != 0)
        .ok_or_else(reference_help)
}

fn normalize_book(name: &str) -> String {
    let name = name.trim();
    for (prefix, number) in [("iii ", "3"), ("ii ", "2"), ("i ", "1")] {
        if name
            .get(..prefix.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(prefix))
        {
            return format!("{number}{}", normalize_book(&name[prefix.len()..]));
        }
    }
    name.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|character| character.to_ascii_lowercase())
        .collect()
}

fn missing_chapter(chapter: u16) -> String {
    format!("This book has no chapter {chapter}.")
}

fn reference_help() -> String {
    "Enter a Bible reference such as John 3:16, Ps 23, or Romans 8:38–39.".into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_edition_contains_all_books_and_source_rows() {
        let library = library();
        assert_eq!(library.len(), 66);
        assert!(BOOKS.iter().all(|book| library.contains_key(book.code)));
        assert_eq!(
            library
                .values()
                .flat_map(|chapters| chapters.values())
                .map(Verses::len)
                .sum::<usize>(),
            31_103
        );
    }

    #[test]
    fn references_support_shortcuts_chapters_and_ranges() {
        let verse = lookup("Jn. 3:16").unwrap();
        assert_eq!(verse.title, "John 3:16");
        assert!(matches!(
            &verse.cues[0].content,
            Content::Text { text, reference: Some(reference) }
                if text.starts_with("For God so loved the world") && reference == "John 3:16 · WEBP"
        ));
        assert_eq!(lookup("Ps 23").unwrap().cues.len(), 6);
        assert_eq!(lookup("I Sam 1:1").unwrap().title, "1 Samuel 1:1");
        assert_eq!(lookup("John 3:36–4:2").unwrap().cues.len(), 3);
        assert_eq!(lookup("Jude 5").unwrap().title, "Jude 1:5");
        assert!(lookup("John 3:17–16").is_err());
        assert!(lookup("John 99:1").is_err());
        assert!(lookup("Luke 17:36").unwrap_err().contains("omitted"));
        assert_eq!(lookup("Acts 8:36–38").unwrap().cues.len(), 2);
    }
}
