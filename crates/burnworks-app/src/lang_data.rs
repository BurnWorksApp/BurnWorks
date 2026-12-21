//! The data and file formats behind lang.rs: the built-in languages, native language names, the gettext .po
//! format of language packs, and the Windows fonts other writing systems need. Nothing here is a BurnWorks word
//! shown to the user (the word list maker skips this file).
use crate::lang::{norm_code, split};
use eframe::egui;
use std::{path::{Path, PathBuf}, sync::Arc};

/// One language: its code (saved in settings), its name as its own speakers write it, and its words.
pub struct Lang { pub code: &'static str, pub name: &'static str, pub(crate) words: &'static str }

/// The languages, English first. Their names are never translated.
pub const LANGS: &[Lang] = &[
    Lang { code: "en", name: "English", words: "" },
    Lang { code: "cs", name: "Čeština", words: include_str!("../lang/cs.txt") },
    Lang { code: "es", name: "Español", words: include_str!("../lang/es.txt") },
    Lang { code: "ru", name: "Русский", words: include_str!("../lang/ru.txt") },
    // A joke: English with some buttons and menus said the Canadian way. Safety words are never changed.
    Lang { code: "en-ca-eh", name: "Canadian, eh? (just for fun)", words: include_str!("../lang/eh.txt") },
];

/// Native names of common languages, for packs that do not give their own (X-BurnWorks-Name).
pub(crate) const NAMES: &[(&str, &str)] = &[
    ("ar", "العربية"), ("bg", "Български"), ("bn", "বাংলা"), ("ca", "Català"), ("cs", "Čeština"), ("da", "Dansk"), ("de", "Deutsch"),
    ("el", "Ελληνικά"), ("es", "Español"), ("et", "Eesti"), ("fa", "فارسی"), ("fi", "Suomi"), ("fil", "Filipino"), ("fr", "Français"),
    ("he", "עברית"), ("hi", "हिन्दी"), ("hr", "Hrvatski"), ("hu", "Magyar"), ("id", "Bahasa Indonesia"), ("it", "Italiano"),
    ("ja", "日本語"), ("ko", "한국어"), ("lt", "Lietuvių"), ("lv", "Latviešu"), ("ms", "Bahasa Melayu"), ("nb", "Norsk bokmål"),
    ("nl", "Nederlands"), ("no", "Norsk"), ("pl", "Polski"), ("pt", "Português"), ("pt-br", "Português (Brasil)"), ("ro", "Română"),
    ("ru", "Русский"), ("sk", "Slovenčina"), ("sl", "Slovenščina"), ("sr", "Српски"), ("sv", "Svenska"), ("ta", "தமிழ்"), ("th", "ไทย"),
    ("tr", "Türkçe"), ("uk", "Українська"), ("ur", "اردو"), ("vi", "Tiếng Việt"), ("zh", "中文"), ("zh-hans", "简体中文"),
    ("zh-cn", "简体中文"), ("zh-hant", "繁體中文"), ("zh-tw", "繁體中文"), ("zh-hk", "繁體中文 (香港)"),
];

/// A language pack's file in the languages folder.
pub(crate) fn pack_file(dir: &Path, code: &str) -> PathBuf { dir.join(format!("{code}.po")) }
pub(crate) fn is_pack_file(p: &Path) -> bool { p.extension().and_then(|x| x.to_str()) == Some("po") }

// ---- Fonts for other writing systems ----
//
// egui's own fonts cover Latin, Greek and Cyrillic. A language written in another script (Chinese, Japanese,
// Korean, Hindi, Thai, Arabic...) gets a font that comes with Windows added behind them.

static FONTS_WANTED: std::sync::Mutex<Option<Vec<&'static str>>> = std::sync::Mutex::new(None);

/// Asks for these fonts from the next frame on (none: egui's own fonts only).
pub(crate) fn want_fonts(f: Vec<&'static str>) { if let Ok(mut w) = FONTS_WANTED.lock() { *w = Some(f); } }

/// The Windows font files a language's words need, beyond egui's own fonts.
pub(crate) fn fonts_for<'a>(words: impl Iterator<Item = &'a str>, code: &str) -> Vec<&'static str> {
    let (mut kana, mut han, mut hangul, mut indic, mut thai, mut rtl) = (false, false, false, false, false, false);
    for s in words {
        for c in s.chars() {
            match c as u32 {
                0x3040..=0x30FF => kana = true,
                0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF => han = true,
                0x1100..=0x11FF | 0x3130..=0x318F | 0xAC00..=0xD7AF => hangul = true,
                0x0900..=0x0DFF => indic = true,
                0x0E00..=0x0E7F => thai = true,
                0x0590..=0x06FF => rtl = true,
                _ => {}
            }
        }
    }
    let traditional = ["zh-hant", "zh-tw", "zh-hk", "zh-mo"].contains(&code);
    let mut f = vec![];
    if kana { f.push("YuGothM.ttc"); }
    if han && !kana { f.push(if traditional { "msjh.ttc" } else { "msyh.ttc" }); }
    if hangul { f.push("malgun.ttf"); }
    if indic { f.push("Nirmala.ttc"); f.push("Nirmala.ttf"); }
    if thai { f.push("LeelawUI.ttf"); }
    if rtl { f.push("segoeui.ttf"); }
    f
}

/// Puts the fonts the chosen language needs in place (called every frame; does something only after a change).
pub fn fonts_tick(ctx: &egui::Context) {
    let Some(want) = FONTS_WANTED.lock().ok().and_then(|mut w| w.take()) else { return };
    let mut defs = egui::FontDefinitions::default();
    let dir = std::env::var_os("WINDIR").map(PathBuf::from).unwrap_or_else(|| "C:\\Windows".into()).join("Fonts");
    for (i, file) in want.iter().enumerate() {
        let Ok(bytes) = std::fs::read(dir.join(file)) else { continue };
        let name = format!("system-{i}");
        defs.font_data.insert(name.clone(), Arc::new(egui::FontData::from_owned(bytes)));
        for fam in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] { defs.families.entry(fam).or_default().push(name.clone()); }
    }
    ctx.set_fonts(defs);
}

// ---- The gettext .po format ----

/// What a .po file holds: its language, name, the usable translations and how many could not be used.
#[derive(Default, Debug)]
pub(crate) struct Po { pub code: Option<String>, pub name: Option<String>, pub good: Vec<(String, String)>, pub bad: usize }

/// "..." in a .po file, with its C escapes, back to plain text.
fn po_unquote(s: &str) -> Option<String> {
    let s = s.trim();
    let inner = s.strip_prefix('"')?.strip_suffix('"')?;
    let mut o = String::with_capacity(inner.len());
    let mut c = inner.chars();
    while let Some(ch) = c.next() {
        if ch != '\\' { o.push(ch); continue; }
        match c.next() { Some('n') => o.push('\n'), Some('t') => o.push('\t'), Some('r') => {} Some('"') => o.push('"'), Some('\\') => o.push('\\'), Some(x) => { o.push('\\'); o.push(x) } None => {} }
    }
    Some(o)
}
fn po_quote(s: &str) -> String {
    let mut o = String::from("\"");
    for ch in s.chars() { match ch { '"' => o.push_str("\\\""), '\\' => o.push_str("\\\\"), '\n' => o.push_str("\\n"), '\t' => o.push_str("\\t"), c => o.push(c) } }
    o.push('"');
    o
}

/// The start of an exported .po file: how to use it, and its header (language, name).
pub(crate) fn po_header(o: &mut String, lang: &str, name: &str) {
    o.push_str("# BurnWorks words, for translating.\n");
    o.push_str("# Open this file in a translation program such as Poedit (free), type each translation under its English,\n");
    o.push_str("# then in BurnWorks choose Language > Language Packs > Load a Language Pack... and pick the saved .po file.\n");
    o.push_str("# Keep every {} part (they show numbers and names). {1}, {2}... may put the parts in another order.\n");
    o.push_str("# Keep the \\n line breaks. Share a finished pack on GitHub so others can use it too.\n");
    o.push_str("msgid \"\"\nmsgstr \"\"\n\"Content-Type: text/plain; charset=UTF-8\\n\"\n");
    o.push_str(&format!("\"Language: {lang}\\n\"\n\"X-BurnWorks-Name: {name}\\n\"\n\"X-Generator: BurnWorks {}\\n\"\n", env!("CARGO_PKG_VERSION")));
}
/// One English text of an exported .po file, with its number and its translation so far.
pub(crate) fn po_entry(o: &mut String, k: u32, english: &str, t: &str) { o.push_str(&format!("\n#. {k}\nmsgid {}\nmsgstr {}\n", po_quote(english), po_quote(t))); }

/// Reads a .po file. Entries marked fuzzy (a guess), with no translation, or whose {} parts or line breaks do
/// not match the English, are left out (the English shows there instead).
pub(crate) fn po_read(text: &str) -> Po {
    #[derive(PartialEq, Clone, Copy)]
    enum F { Nothing, Ctx, Id, Plural, Str, OtherStr }
    let mut po = Po::default();
    let (mut id, mut st, mut field, mut fuzzy, mut started) = (String::new(), String::new(), F::Nothing, false, false);
    let finish = |id: &mut String, st: &mut String, fuzzy: &mut bool, started: &mut bool, po: &mut Po| {
        if *started {
            if id.is_empty() {
                for l in st.lines() {
                    if let Some((k, v)) = l.split_once(':') {
                        match k.trim() { "Language" if !v.trim().is_empty() => po.code = Some(norm_code(v)), "X-BurnWorks-Name" if !v.trim().is_empty() => po.name = Some(v.trim().to_string()), _ => {} }
                    }
                }
            } else if !st.trim().is_empty() && !*fuzzy {
                let (_, ep) = split(id); let (_, tp) = split(st);
                if ep.len() == tp.len() && (!id.contains('\n') || st.contains('\n')) { po.good.push((id.clone(), st.clone())); } else { po.bad += 1; }
            }
        }
        id.clear(); st.clear(); *fuzzy = false; *started = false;
    };
    for line in text.lines() {
        let l = line.trim();
        if l.is_empty() { finish(&mut id, &mut st, &mut fuzzy, &mut started, &mut po); field = F::Nothing; continue; }
        if let Some(flags) = l.strip_prefix("#,") { if field != F::Nothing { finish(&mut id, &mut st, &mut fuzzy, &mut started, &mut po); field = F::Nothing; } fuzzy = flags.contains("fuzzy"); continue; }
        if l.starts_with('#') { continue; }
        let (key, rest) = match l.find(|c: char| c.is_whitespace()) { Some(i) => (&l[..i], &l[i..]), None => (l, "") };
        let f = match key {
            "msgctxt" => F::Ctx, "msgid" => F::Id, "msgid_plural" => F::Plural, "msgstr" | "msgstr[0]" => F::Str,
            k if k.starts_with("msgstr[") => F::OtherStr,
            _ => { if let Some(t) = po_unquote(l) { match field { F::Id => id.push_str(&t), F::Str => st.push_str(&t), _ => {} } } continue; }
        };
        if matches!(f, F::Ctx | F::Id) && matches!(field, F::Str | F::OtherStr) { finish(&mut id, &mut st, &mut fuzzy, &mut started, &mut po); }
        started = true;
        field = f;
        if let Some(t) = po_unquote(rest) { match f { F::Id => id.push_str(&t), F::Str => st.push_str(&t), _ => {} } }
    }
    finish(&mut id, &mut st, &mut fuzzy, &mut started, &mut po);
    po
}
