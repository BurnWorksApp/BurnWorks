//! Language packs: BurnWorks' words in other languages (Language menu, or Help > Language).
//!
//! lang/keys.txt lists the English words, one per line as "number<TAB>English". Each language has its own file,
//! lang/<code>.txt, with "number<TAB>translation" lines. In both, a new line is written \n, a tab \t and a
//! backslash \\. Anything without a translation stays in English.
//!
//! Every button, menu, label, tooltip and window title is shown through egui's text hook (vendor/egui), so the
//! code keeps its English words and the translation happens where the text is drawn. Text made with numbers or
//! names in it, like "{} shapes selected", is matched by its pattern; a translation can put the parts in another
//! order with {1}, {2}, ... (the first, second, ... part of the English).
use eframe::egui;
use std::{collections::HashMap, sync::{Arc, Mutex, RwLock}};

/// One language: its code (saved in settings), its name as its own speakers write it, and its words.
pub struct Lang { pub code: &'static str, pub name: &'static str, words: &'static str }

/// The languages, English first. Their names are never translated.
pub const LANGS: &[Lang] = &[
    Lang { code: "en", name: "English", words: "" },
    Lang { code: "cs", name: "Čeština", words: include_str!("../lang/cs.txt") },
    Lang { code: "es", name: "Español", words: include_str!("../lang/es.txt") },
    Lang { code: "ru", name: "Русский", words: include_str!("../lang/ru.txt") },
    // A joke: English with some buttons and menus said the Canadian way. Safety words are never changed.
    Lang { code: "en-ca-eh", name: "Canadian, eh? (just for fun)", words: include_str!("../lang/eh.txt") },
];

/// Where people ask for another language: a new GitHub enhancement request, its title started for them.
pub const REQUEST_URL: &str = "https://github.com/BurnWorksApp/BurnWorks/issues/new?labels=enhancement&title=Language%20request%3A%20";

const KEYS: &str = include_str!("../lang/keys.txt");

/// One piece of a translated pattern: words, or the n-th part taken from the English text.
#[derive(Debug, Clone, PartialEq)]
enum Part { Words(String), Arg(usize) }

/// A pattern: the English words between its {} parts, and the translation's pieces.
struct Pattern { english: Vec<String>, out: Vec<Part>, words: usize }

struct Table { exact: HashMap<String, String>, patterns: Vec<Pattern>, seen: Mutex<HashMap<String, Option<String>>> }

#[cfg_attr(test, allow(dead_code))]
static CURRENT: RwLock<Option<Arc<Table>>> = RwLock::new(None);

/// "\n", "\t" and "\\" in a language file, back to what they stand for.
fn unescape(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    let mut c = s.chars();
    while let Some(ch) = c.next() {
        if ch != '\\' { o.push(ch); continue; }
        match c.next() { Some('n') => o.push('\n'), Some('t') => o.push('\t'), Some('\\') => o.push('\\'), Some(x) => { o.push('\\'); o.push(x) } None => o.push('\\') }
    }
    o
}

/// The "number<TAB>text" lines of a file. Lines that do not start with a number (blank lines, notes) are skipped.
fn lines(file: &str) -> impl Iterator<Item = (u32, String)> + '_ {
    file.lines().filter_map(|l| { let (n, t) = l.split_once('\t')?; Some((n.trim().parse().ok()?, unescape(t.trim_end_matches('\r')))) })
}

/// Splits format text at its {} parts: the words between them, and each part's text ("{}", "{:.1}", "{name}").
/// "{{" and "}}" are a plain { and }.
fn split(s: &str) -> (Vec<String>, Vec<String>) {
    let (mut words, mut parts, mut cur) = (vec![], vec![], String::new());
    let b: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < b.len() {
        if b[i] == '{' && b.get(i + 1) == Some(&'{') { cur.push('{'); i += 2; continue; }
        if b[i] == '}' && b.get(i + 1) == Some(&'}') { cur.push('}'); i += 2; continue; }
        if b[i] == '{' {
            if let Some(len) = b[i..].iter().position(|&c| c == '}') {
                let inner: String = b[i + 1..i + len].iter().collect();
                if inner.chars().all(|c| c.is_alphanumeric() || "_:.?#<>^+-$".contains(c)) {
                    words.push(std::mem::take(&mut cur)); parts.push(format!("{{{inner}}}")); i += len + 1; continue;
                }
            }
        }
        cur.push(b[i]); i += 1;
    }
    words.push(cur);
    (words, parts)
}

fn table(code: &str) -> Option<Table> { table_from(LANGS.iter().find(|l| l.code == code && !l.words.is_empty())?.words) }
fn table_from(words: &'static str) -> Option<Table> {
    let english: HashMap<u32, String> = lines(KEYS).collect();
    let (mut exact, mut patterns) = (HashMap::new(), vec![]);
    for (n, t) in lines(words) {
        let Some(e) = english.get(&n) else { continue };
        if t.trim().is_empty() || &t == e { continue; }
        // The translation keeps the spaces at the ends of the English ("Speed " + a number).
        let t = format!("{}{}{}", &e[..e.len() - e.trim_start().len()], t.trim(), &e[e.trim_end().len()..]);
        let (ew, ep) = split(e);
        if ep.is_empty() { exact.insert(e.clone(), t); continue; }
        // A pattern needs some words of its own: "{} {}" would match anything.
        let words = ew.iter().map(|w| w.chars().filter(|c| c.is_alphabetic()).count()).sum();
        if words < 2 { continue; }
        let (tw, tp) = split(&t);
        let mut out = vec![];
        let mut next = 0;
        for (i, w) in tw.iter().enumerate() {
            if !w.is_empty() { out.push(Part::Words(w.clone())); }
            if let Some(p) = tp.get(i) {
                let k = match p[1..p.len() - 1].parse::<usize>() { Ok(k) if k >= 1 && k <= ep.len() => k - 1, _ => { let k = next; next += 1; k } };
                out.push(Part::Arg(k.min(ep.len() - 1)));
            }
        }
        patterns.push(Pattern { english: ew, out, words });
    }
    // The most specific pattern first.
    patterns.sort_by(|a, b| b.words.cmp(&a.words));
    Some(Table { exact, patterns, seen: Mutex::new(HashMap::new()) })
}

impl Table {
    fn find(&self, s: &str) -> Option<String> { self.find_in(s, 0) }
    /// A text, matched exactly or by a pattern. A part of a pattern is itself translated, one level deep
    /// (" 15 hour(s) ago" inside "... was auto-saved{}.").
    fn find_in(&self, s: &str, depth: usize) -> Option<String> {
        if let Some(t) = self.exact.get(s) { return Some(t.clone()); }
        'next: for p in &self.patterns {
            let (first, last) = (&p.english[0], &p.english[p.english.len() - 1]);
            if !s.starts_with(first.as_str()) || !s[first.len()..].ends_with(last.as_str()) || s.len() < first.len() + last.len() { continue; }
            let body = &s[first.len()..s.len() - last.len()];
            let mut args = vec![];
            let mut rest = body;
            for w in &p.english[1..p.english.len() - 1] {
                // An empty piece between two parts ("{}{}") cannot be split: the second part is left empty.
                let Some(at) = (if w.is_empty() { Some(rest.len()) } else { rest.find(w.as_str()) }) else { continue 'next };
                args.push(&rest[..at]); rest = &rest[at + w.len()..];
            }
            args.push(rest);
            let mut o = String::new();
            for part in &p.out {
                match part {
                    Part::Words(w) => o.push_str(w),
                    // A part that is itself a known word ("Fill", "Line") is translated too.
                    Part::Arg(k) => {
                        let a = args.get(*k).copied().unwrap_or("");
                        let inner = a.trim();
                        let found = if inner.is_empty() { None } else if depth == 0 { self.find_in(inner, 1) } else { self.exact.get(inner).cloned() };
                        match found { Some(t) => { o.push_str(&a[..a.len() - a.trim_start().len()]); o.push_str(&t); o.push_str(&a[a.trim_end().len()..]); } None => o.push_str(a) }
                    }
                }
            }
            return Some(o);
        }
        None
    }
}

/// The text to show for an English text, in the chosen language; None keeps it as it is.
pub fn translate(s: &str) -> Option<String> {
    if s.is_empty() || LANGS.iter().any(|l| l.name == s) { return None; }
    let t = now()?;
    if let Some(t) = t.exact.get(s) { return Some(t.clone()); }
    if let Ok(seen) = t.seen.lock() { if let Some(r) = seen.get(s) { return r.clone(); } }
    let r = t.find(s);
    if let Ok(mut seen) = t.seen.lock() { if seen.len() > 20_000 { seen.clear(); } seen.insert(s.to_string(), r.clone()); }
    r
}

/// The words in the chosen language, for text BurnWorks draws itself (not through a widget).
pub fn tr(s: &str) -> String { translate(s).unwrap_or_else(|| s.to_string()) }

/// Shows BurnWorks in this language from the next frame on. An unknown code (or "en") is English.
pub fn set(code: &str) {
    let t = table(code).map(Arc::new);
    let on = t.is_some();
    keep(t);
    if let Ok(mut c) = LANG_OF.write() { *c = LANGS.iter().find(|l| l.code == code && on).map_or("en", |l| l.code); }
    #[cfg(test)]
    let on = true;
    egui::widget_text::set_translator(if on { Some(translate) } else { None });
}

/// The language now shown ("en" when none is chosen).
pub fn current() -> &'static str { LANG_OF.read().map_or("en", |c| *c) }
static LANG_OF: RwLock<&'static str> = RwLock::new("en");

// Tests run side by side: each test thread has its own language, so one test's language never shows in another's.
#[cfg(test)]
thread_local! { static HERE: std::cell::RefCell<Option<Arc<Table>>> = const { std::cell::RefCell::new(None) }; }
fn now() -> Option<Arc<Table>> {
    #[cfg(test)]
    return HERE.with(|h| h.borrow().clone());
    #[cfg(not(test))]
    CURRENT.read().ok()?.clone()
}
fn keep(t: Option<Arc<Table>>) {
    #[cfg(test)]
    HERE.with(|h| *h.borrow_mut() = t.clone());
    #[cfg(not(test))]
    if let Ok(mut c) = CURRENT.write() { *c = t; }
}
