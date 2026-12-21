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
use std::{collections::HashMap, path::{Path, PathBuf}, sync::{Arc, Mutex, RwLock}};
// The language list, the .po file format, native language names and fonts: code and data, never shown as
// BurnWorks words, so they live where the word list maker does not look.
pub use crate::lang_data::{Lang, LANGS, fonts_tick};
use crate::lang_data::*;

/// Where language packs people made are shared.
pub const PACKS_URL: &str = "https://github.com/BurnWorksApp/BurnWorks/tree/main/languages";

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
pub(crate) fn split(s: &str) -> (Vec<String>, Vec<String>) {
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

/// The (English, translation) pairs of a built-in language file.
fn builtin_pairs(words: &str) -> Vec<(String, String)> {
    let english: HashMap<u32, String> = lines(KEYS).collect();
    lines(words).filter_map(|(n, t)| Some((english.get(&n)?.clone(), t))).collect()
}

/// All the words of a language: the built-in ones, then those of a language pack in `dir` with the same code
/// on top (a pack can add a language, or correct words of a built-in one).
fn pairs_in(dir: Option<&Path>, code: &str) -> Vec<(String, String)> {
    let mut all = LANGS.iter().find(|l| l.code == code).map(|l| builtin_pairs(l.words)).unwrap_or_default();
    if let Some(p) = dir.map(|d| pack_file(d, code)).filter(|p| p.is_file()) {
        if let Ok(text) = read_small(&p) {
            let mut at: HashMap<String, usize> = all.iter().enumerate().map(|(i, (e, _))| (e.clone(), i)).collect();
            for (e, t) in po_read(&text).good {
                match at.get(&e) { Some(&i) => all[i].1 = t, None => { at.insert(e.clone(), all.len()); all.push((e, t)); } }
            }
        }
    }
    all
}

fn table(code: &str) -> Option<Table> { build(pairs_in(folder().as_deref(), code)) }
#[cfg(test)]
fn table_from(words: &'static str) -> Option<Table> { build(builtin_pairs(words)) }
fn build(pairs: Vec<(String, String)>) -> Option<Table> {
    if pairs.is_empty() { return None; }
    let (mut exact, mut patterns) = (HashMap::new(), vec![]);
    for (e, t) in &pairs {
        let (e, t) = (e.clone(), t.clone());
        let e = &e;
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
    want_fonts(t.as_deref().map(|t| fonts_for(t.exact.values().map(|s| s.as_str()).chain(t.patterns.iter().flat_map(|p| p.out.iter()).filter_map(|x| if let Part::Words(w) = x { Some(w.as_str()) } else { None })), code)).unwrap_or_default());
    keep(t);
    if let Ok(mut c) = LANG_OF.write() { *c = if on { code.to_string() } else { "en".into() }; }
    #[cfg(test)]
    let on = true;
    egui::widget_text::set_translator(if on { Some(translate) } else { None });
}

/// The language now shown ("en" when none is chosen).
pub fn current() -> String { LANG_OF.read().ok().map(|c| c.clone()).filter(|c| !c.is_empty()).unwrap_or_else(|| "en".into()) }
static LANG_OF: RwLock<String> = RwLock::new(String::new());

// ---- Language packs from files ----
//
// A language pack is a standard gettext .po file (the format Poedit, Weblate and most translation tools use):
// msgid is the English text, msgstr its translation. Export for Translating writes one with every English
// text; Load a Language Pack copies a finished one into the languages folder, where it shows in the menu.

/// Where language packs are kept: the "languages" folder next to BurnWorks's settings.
pub fn folder() -> Option<PathBuf> { crate::data_dir().map(|d| d.join("languages")) }

/// A language pack in the languages folder.
#[derive(Clone, Debug, PartialEq)]
pub struct Pack { pub code: String, pub name: String }

static PACKS: std::sync::Mutex<Option<Vec<Pack>>> = std::sync::Mutex::new(None);

/// The language packs in the languages folder (read once, and again after one is loaded or removed).
pub fn packs() -> Vec<Pack> {
    let Ok(mut p) = PACKS.lock() else { return vec![] };
    p.get_or_insert_with(|| folder().map(|d| packs_in(&d)).unwrap_or_default()).clone()
}
fn forget_packs() { if let Ok(mut p) = PACKS.lock() { *p = None; } }

fn packs_in(dir: &Path) -> Vec<Pack> {
    let mut v: Vec<Pack> = std::fs::read_dir(dir).into_iter().flatten().flatten().filter_map(|e| {
        let p = e.path();
        if !is_pack_file(&p) { return None; }
        let code = p.file_stem()?.to_str()?.to_string();
        if !good_code(&code) { return None; }
        let po = po_read(&read_small(&p).ok()?);
        Some(Pack { name: po.name.clone().unwrap_or_else(|| name_of(&code)), code })
    }).collect();
    v.sort_by(|a, b| a.name.cmp(&b.name));
    v
}

/// A language code BurnWorks can keep: 2 to 10 letters, digits or dashes ("de", "pt-br", "zh-hant").
/// Its first part is the 2- or 3-letter language, so a file named "words.po" is not taken for a language.
fn good_code(c: &str) -> bool {
    let first = c.split('-').next().unwrap_or("");
    (2..=10).contains(&c.len()) && (2..=3).contains(&first.len()) && first.chars().all(|ch| ch.is_ascii_lowercase()) && c.chars().all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '-') && !c.ends_with('-')
}
/// "de_DE" or "pt-BR" from a file, as BurnWorks writes codes ("de-de", "pt-br").
pub(crate) fn norm_code(c: &str) -> String { c.trim().split(['@', '.']).next().unwrap_or("").replace('_', "-").to_ascii_lowercase() }
fn name_of(code: &str) -> String {
    if let Some(l) = LANGS.iter().find(|l| l.code == code) { return l.name.into(); }
    let find = |c: &str| NAMES.iter().find(|(k, _)| *k == c).map(|(_, n)| n.to_string());
    find(code).or_else(|| find(code.split('-').next().unwrap_or(""))).unwrap_or_else(|| code.to_uppercase())
}

/// A language file is never bigger than this.
const MOST: u64 = 8 << 20;
fn read_small(p: &Path) -> Result<String, String> {
    if std::fs::metadata(p).map_err(|e| e.to_string())?.len() > MOST { return Err("That file is too big to be a language pack.".into()); }
    let b = std::fs::read(p).map_err(|e| e.to_string())?;
    let s = String::from_utf8(b).map_err(|_| "That file is not a language pack (it must be saved as UTF-8 text).".to_string())?;
    Ok(s.trim_start_matches('\u{feff}').to_string())
}

/// Writes a .po file with every English text of BurnWorks and, for a language, its words so far.
pub fn export(path: &Path, code: &str) -> Result<usize, String> { export_from(folder().as_deref(), path, code) }
fn export_from(dir: Option<&Path>, path: &Path, code: &str) -> Result<usize, String> {
    let have: HashMap<String, String> = if code == "en" { HashMap::new() } else { pairs_in(dir, code).into_iter().collect() };
    let lang = if code == "en" { String::new() } else { code.to_string() };
    let mut o = String::new();
    po_header(&mut o, &lang, &if code == "en" { String::new() } else { name_of(code) });
    let mut n = 0;
    for (k, e) in lines(KEYS) {
        let t = have.get(&e).cloned().unwrap_or_default();
        po_entry(&mut o, k, &e, &t);
        n += 1;
    }
    std::fs::write(path, o).map_err(|e| e.to_string())?;
    Ok(n)
}

/// Copies a finished .po file into the languages folder. Gives the pack's code and what to tell the user.
pub fn install(src: &Path) -> Result<(String, String), String> {
    let dir = folder().ok_or("BurnWorks's settings folder could not be found.")?;
    let r = install_into(&dir, src);
    forget_packs();
    r
}
fn install_into(dir: &Path, src: &Path) -> Result<(String, String), String> {
    let text = read_small(src)?;
    let po = po_read(&text);
    let code = po.code.clone().filter(|c| good_code(c)).or_else(|| src.file_stem().and_then(|s| s.to_str()).map(norm_code).filter(|c| good_code(c)))
        .ok_or("That language pack does not say which language it is.\n\nHow to fix it: in Poedit, choose Translation > Properties and set the language, then save; or name the file after the language, like de.po.")?;
    if po.good.is_empty() { return Err(format!("That file has no translations BurnWorks can use{}.\n\nHow to fix it: translate some words and save the file again (words marked \"needs work\" or fuzzy are left out).", if po.bad > 0 { format!(" ({} had their {{}} parts or line breaks changed)", po.bad) } else { String::new() })); }
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    std::fs::write(pack_file(dir, &code), &text).map_err(|e| e.to_string())?;
    let name = po.name.clone().unwrap_or_else(|| name_of(&code));
    let mut msg = format!("Loaded the {name} language pack: {} translation(s).", po.good.len());
    if po.bad > 0 { msg.push_str(&format!(" {} were left out because their {{}} parts or line breaks do not match the English.", po.bad)); }
    if LANGS.iter().any(|l| l.code == code && !l.words.is_empty()) { msg.push_str(" Its words replace the built-in ones where they differ."); }
    Ok((code, msg))
}

/// Takes a language pack out of the languages folder.
pub fn remove(code: &str) -> Result<(), String> {
    let p = folder().ok_or("BurnWorks's settings folder could not be found.")?; let p = pack_file(&p, code);
    let r = if p.is_file() { std::fs::remove_file(p).map_err(|e| e.to_string()) } else { Ok(()) };
    forget_packs();
    r
}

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
