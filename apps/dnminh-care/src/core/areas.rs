//! Where a download belongs by the work it is part of, never by its file type.
//!
//! The rules are data: areas and their sections, the owner's products and suppliers, and a list
//! of rules that each carry a confidence. The book built into the app (`areas.json` beside this
//! file) is the default; a file of the same shape in the data folder is laid over it, so a new
//! product, a new supplier or another name for an area needs no new build.
//!
//! Every rule that fits is weighed; the surest one decides. Below the book's threshold nothing
//! is guessed: the item waits in its own area until the user says where it goes.

use super::text::{fold, safe_folder_name, split_ext, strip_copy_mark, whole_words, words, Token};
use serde::Deserialize;
use std::collections::{HashMap, HashSet};

const BUILTIN: &str = include_str!("areas.json");

/// A book with made-up products, suppliers and sites laid over the built-in one, the way a
/// user's own file is. Tests use it: no real name belongs in this repository.
#[cfg(test)]
pub(crate) fn sample() -> Book {
    let b = Book::with(Some(include_str!("../../tests/areas-mau.json")));
    assert_eq!(b.note, None);
    b
}

/// Area that takes what no rule is sure about.
pub const WAITING: &str = "cho-xep";

// ---- what the book looks like on disk ------------------------------------------------------

/// Signals a rule asks for. All that are named must hold; lists hold when any entry does.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
struct When {
    /// A container number with a correct ISO 6346 check digit.
    cont: Option<bool>,
    /// The serial of a Vietnamese e-invoice, such as 1C26TAA.
    hddt: Option<bool>,
    /// Program code, by its extension or by the words in `ma`.
    ma: Option<bool>,
    /// A name in capitals joined by underscores, the way generated work packages are named.
    hoa_gach: Option<bool>,
    /// Nothing but numbers, as chat apps name the pictures they save.
    toan_so: Option<bool>,
    /// One of the owner's products is named.
    sp: Option<bool>,
    /// A known supplier or customer is named.
    ncc: Option<bool>,
    /// Name patterns, see `Piece`.
    nhan: Vec<String>,
    /// Extensions, `@group` from `nhom_duoi`, `@thu-muc` for a folder, or "" for none.
    duoi: Vec<String>,
    /// Sites the file was downloaded from.
    trang: Vec<String>,
    /// What an archive holds, as `pack::contents` names it.
    ruot: Vec<String>,
    /// None of these may fit.
    khong: Vec<When>,
    /// Each of these must fit too.
    va: Vec<When>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Split {
    ve: String,
    khi: When,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct RawArea {
    id: String,
    ten: String,
    mau: String,
    toi: String,
    hinh: String,
    con: Vec<String>,
    mac_dinh: String,
    chia: Vec<Split>,
    /// For an area the user adds: the id of the area it comes after.
    sau: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Named {
    ten: String,
    nhan: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct RawRule {
    ten: String,
    khi: When,
    ve: String,
    chac: u8,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct RawCode {
    duoi: Vec<String>,
    nhan: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Raw {
    nguong: Option<u8>,
    giu_ban: Option<usize>,
    ban_cai: Option<String>,
    ban_cu: Option<String>,
    mang: Vec<RawArea>,
    nhom_duoi: HashMap<String, Vec<String>>,
    ma: RawCode,
    san_pham: Vec<Named>,
    loai_san_pham: Vec<Split>,
    loai_mac_dinh: Option<String>,
    nha_cung_cap: Vec<Named>,
    luat: Vec<RawRule>,
    /// Names of built-in rules to switch off.
    tat: Vec<String>,
    thu_muc_cu: Vec<String>,
    hop_den: Vec<String>,
    app_chat: Vec<String>,
}

/// Lays the user's book over the built-in one. What the user wrote comes first, so it wins ties.
fn lay_over(base: &mut Raw, top: Raw) {
    fn front<T>(base: &mut Vec<T>, mut top: Vec<T>) {
        top.append(base);
        *base = top;
    }
    base.nguong = top.nguong.or(base.nguong);
    base.giu_ban = top.giu_ban.or(base.giu_ban);
    base.ban_cai = top.ban_cai.or(base.ban_cai.take());
    base.ban_cu = top.ban_cu.or(base.ban_cu.take());
    base.loai_mac_dinh = top.loai_mac_dinh.or(base.loai_mac_dinh.take());
    for a in top.mang {
        match base.mang.iter_mut().find(|b| b.id == a.id) {
            Some(b) => {
                for (mine, theirs) in
                    [(&mut b.ten, a.ten), (&mut b.mau, a.mau), (&mut b.toi, a.toi), (&mut b.hinh, a.hinh), (&mut b.mac_dinh, a.mac_dinh)]
                {
                    if !theirs.is_empty() {
                        *mine = theirs;
                    }
                }
                if !a.con.is_empty() {
                    b.con = a.con;
                }
                front(&mut b.chia, a.chia);
            }
            // After the area it names; else before the waiting area, which stays last.
            None => {
                let at = base.mang.iter().position(|b| b.id == a.sau).map_or(base.mang.len().saturating_sub(1), |i| i + 1);
                base.mang.insert(at, a);
            }
        }
    }
    for (k, v) in top.nhom_duoi {
        base.nhom_duoi.entry(k).or_default().extend(v);
    }
    base.ma.duoi.extend(top.ma.duoi);
    base.ma.nhan.extend(top.ma.nhan);
    front(&mut base.san_pham, top.san_pham);
    front(&mut base.loai_san_pham, top.loai_san_pham);
    front(&mut base.nha_cung_cap, top.nha_cung_cap);
    base.luat.retain(|r| !top.tat.contains(&r.ten));
    front(&mut base.luat, top.luat);
    base.thu_muc_cu.extend(top.thu_muc_cu);
    base.hop_den.extend(top.hop_den);
    base.app_chat.extend(top.app_chat);
}

// ---- the book in the shape the rules run on -------------------------------------------------

/// One piece of a name pattern. A pattern is pieces joined by " + "; all of them must be found.
#[derive(Clone, Debug, PartialEq)]
enum Piece {
    /// Whole words in a row, compared without accents or case. `#` is any number, a leading `^`
    /// ties the phrase to the start of the name and a trailing `$` to its end.
    Words { keys: Vec<String>, start: bool, end: bool, quick: Option<String> },
    /// `~text`: anywhere in the name once separators are gone.
    Inside(String),
    /// `=TEXT`: one word exactly as written, capitals included.
    Exact(String),
    /// `.ext`
    Ext(String),
    /// `@group` of extensions, `@ma` for program code.
    Class(String),
}

#[derive(Clone, Debug, PartialEq)]
struct Pattern(Vec<Piece>);

impl Pattern {
    fn parse(text: &str) -> Pattern {
        Pattern(
            text.split(" + ")
                .map(str::trim)
                .filter(|p| !p.is_empty())
                .map(|p| {
                    if let Some(r) = p.strip_prefix('~') {
                        Piece::Inside(squash(r))
                    } else if let Some(r) = p.strip_prefix('=') {
                        Piece::Exact(r.to_owned())
                    } else if let Some(r) = p.strip_prefix('.') {
                        Piece::Ext(r.to_ascii_lowercase())
                    } else if let Some(r) = p.strip_prefix('@') {
                        Piece::Class(r.to_owned())
                    } else {
                        let start = p.starts_with('^');
                        let end = p.ends_with('$');
                        // Read the pattern the way names are read, so "x64" is "x" and "64" here too.
                        let keys: Vec<String> = p
                            .trim_start_matches('^')
                            .trim_end_matches('$')
                            .split_whitespace()
                            .flat_map(|w| if w == "#" { vec![w.to_owned()] } else { whole_words(w).into_iter().map(|t| t.key).collect() })
                            .collect();
                        let plain = !start && !end && keys.len() <= GRAM && keys.iter().all(|k| k != "#");
                        let quick = plain.then(|| keys.join(" "));
                        Piece::Words { keys, start, end, quick }
                    }
                })
                .collect(),
        )
    }
}

/// Longest run of words kept ready for a direct lookup.
const GRAM: usize = 4;

fn squash(s: &str) -> String {
    fold(s).chars().filter(|c| c.is_alphanumeric()).collect()
}

#[derive(Clone, Debug, Default)]
struct Cond {
    cont: Option<bool>,
    invoice: Option<bool>,
    code: Option<bool>,
    snake: Option<bool>,
    numeric: Option<bool>,
    product: Option<bool>,
    supplier: Option<bool>,
    names: Vec<Pattern>,
    exts: Vec<String>,
    hosts: Vec<String>,
    packs: Vec<String>,
    none: Vec<Cond>,
    also: Vec<Cond>,
}

impl Cond {
    fn from(w: &When) -> Cond {
        Cond {
            cont: w.cont,
            invoice: w.hddt,
            code: w.ma,
            snake: w.hoa_gach,
            numeric: w.toan_so,
            product: w.sp,
            supplier: w.ncc,
            names: w.nhan.iter().map(|p| Pattern::parse(p)).collect(),
            exts: w.duoi.iter().map(|e| e.to_lowercase()).collect(),
            hosts: w.trang.iter().map(|h| h.to_lowercase()).collect(),
            packs: w.ruot.clone(),
            none: w.khong.iter().map(Cond::from).collect(),
            also: w.va.iter().map(Cond::from).collect(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Part {
    Text(String),
    Month,
    Cont,
    Product,
    Bucket,
}

#[derive(Clone, Debug)]
struct Rule {
    name: String,
    when: Cond,
    area: usize,
    path: Vec<Part>,
    sure: u8,
}

/// One of the large folders.
#[derive(Clone, Debug, PartialEq)]
pub struct Area {
    pub id: String,
    pub name: String,
    /// 0xRRGGBB
    pub color: u32,
    /// The darker shade of the folder's back.
    pub dark: u32,
    /// Name of the small picture on the folder.
    pub glyph: String,
    pub subs: Vec<String>,
    /// Section for what fits the area but none of its sections.
    pub default: String,
}

#[derive(Clone, Debug)]
pub struct Book {
    pub threshold: u8,
    /// How many releases of a product stay at hand.
    pub keep: usize,
    /// Section of a product for its installable builds, and the one for those that are superseded.
    pub release: String,
    pub old: String,
    pub areas: Vec<Area>,
    splits: Vec<Vec<(String, Cond)>>,
    classes: HashMap<String, HashSet<String>>,
    code_exts: HashSet<String>,
    code_names: Vec<Pattern>,
    products: Vec<(String, Vec<Pattern>)>,
    buckets: Vec<(String, Cond)>,
    bucket_default: String,
    suppliers: Vec<(String, Vec<Pattern>)>,
    rules: Vec<Rule>,
    /// Area whose sections are the products.
    product_area: Option<usize>,
    legacy: Vec<String>,
    inboxes: Vec<String>,
    chats: Vec<String>,
    /// What was wrong with the user's file, when it could not be used.
    pub note: Option<String>,
}

/// One folder on the way from an area to an item's place.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Seg {
    Name(String),
    /// Year and month the container's papers started to arrive; filled in by the planner.
    Month,
    /// The container's own folder; the planner may add the supplier's name.
    Cont(String),
}

/// Where an item belongs and how the rules got there.
#[derive(Clone, Debug, PartialEq)]
pub struct Verdict {
    pub area: usize,
    pub path: Vec<Seg>,
    /// 0 to 100.
    pub sure: u8,
    /// One line for the user, in Vietnamese.
    pub why: String,
    /// Name of the rule that decided, empty when none did.
    pub rule: String,
    pub cont: Option<String>,
    pub product: Option<String>,
    pub supplier: Option<String>,
}

/// What the rules may look at.
#[derive(Clone, Copy, Debug, Default)]
pub struct Item<'a> {
    pub name: &'a str,
    pub is_dir: bool,
    /// Page the download was started from, e.g. "chatgpt.com".
    pub host: &'a str,
    /// Server that sent the bytes, when it differs.
    pub server: &'a str,
    /// What an archive holds.
    pub pack: Option<&'a str>,
}

/// An item one level inside a folder.
#[derive(Clone, Debug, Default)]
pub struct Inner {
    pub name: String,
    pub is_dir: bool,
}

/// Everything about one name that the rules ask for, worked out once.
struct Look<'a> {
    it: &'a Item<'a>,
    /// The name as words, read two ways: "PackingList" as two words, and "ChatGPT" as one.
    toks: [Vec<Token>; 2],
    grams: HashSet<String>,
    squashed: String,
    ext: String,
    cont: Option<String>,
    invoice: bool,
    snake: bool,
    numeric: bool,
    code: bool,
    product: Option<(usize, String)>,
    supplier: Option<(usize, String)>,
}

impl Default for Book {
    fn default() -> Book {
        Book::builtin()
    }
}

impl Book {
    /// The rules that come with the app.
    pub fn builtin() -> Book {
        let raw: Raw = serde_json::from_str(BUILTIN).expect("built-in areas.json");
        compile(raw).expect("built-in areas.json")
    }

    /// The built-in rules with the user's own file laid over them. A file that cannot be used
    /// changes nothing; `note` then says why.
    pub fn with(user: Option<&str>) -> Book {
        let Some(text) = user.filter(|t| !t.trim().is_empty()) else { return Book::builtin() };
        let made = serde_json::from_str::<Raw>(text).map_err(|e| e.to_string()).and_then(|top| {
            let mut raw: Raw = serde_json::from_str(BUILTIN).expect("built-in areas.json");
            lay_over(&mut raw, top);
            compile(raw)
        });
        match made {
            Ok(b) => b,
            Err(e) => Book { note: Some(format!("areas.json chưa dùng được: {e}")), ..Book::builtin() },
        }
    }

    /// Area whose sections are the owner's products.
    pub fn product_area(&self) -> Option<usize> {
        self.product_area
    }

    /// The folder below which every container has one of its own, and whether a folder for the
    /// month lies in between.
    pub fn cont_home(&self) -> Option<(String, bool)> {
        let r = self.rules.iter().find(|r| r.path.contains(&Part::Cont))?;
        let mut home = self.areas[r.area].name.clone();
        let mut by_month = false;
        for p in &r.path {
            match p {
                Part::Text(t) => {
                    home.push('\\');
                    home.push_str(t);
                }
                Part::Month => by_month = true,
                _ => break,
            }
        }
        Some((home, by_month))
    }

    pub fn area(&self, id: &str) -> Option<usize> {
        self.areas.iter().position(|a| a.id == id)
    }

    pub fn waiting(&self) -> usize {
        self.area(WAITING).unwrap_or(self.areas.len() - 1)
    }

    pub fn is_waiting(&self, v: &Verdict) -> bool {
        v.area == self.waiting()
    }

    /// The area a folder at the top of the tree belongs to, by its name.
    pub fn area_of_folder(&self, name: &str) -> Option<usize> {
        let key = fold(name);
        self.areas.iter().position(|a| fold(&a.name) == key)
    }

    /// Folders an earlier version made. `rel` is the path below the root.
    pub fn is_legacy(&self, rel: &str) -> bool {
        let key = fold(rel);
        self.legacy.iter().any(|l| match l.strip_suffix(r"\*") {
            Some(parent) => key.rsplit_once('\\').is_some_and(|(p, _)| p == parent),
            None => *l == key,
        })
    }

    /// Folders that browsers and download managers fill, by name.
    pub fn is_inbox_name(&self, name: &str) -> bool {
        let key = fold(name);
        self.inboxes.iter().any(|p| match p.strip_prefix("* ") {
            Some(tail) => key.ends_with(&format!(" {tail}")),
            None => *p == key,
        })
    }

    /// Folders a chat app keeps for itself. They are never opened.
    pub fn is_chat(&self, name: &str) -> bool {
        let key = fold(name);
        self.chats.contains(&key)
    }

    /// Sections of an area a user may send an item to. For the area of the owner's own work
    /// these are the products, followed by its fixed sections.
    pub fn sections(&self, area: usize) -> Vec<String> {
        let mut v = Vec::new();
        if self.product_area == Some(area) {
            for (name, _) in &self.products {
                if !v.contains(name) {
                    v.push(name.clone());
                }
            }
        }
        v.extend(self.areas[area].subs.iter().cloned());
        v
    }

    /// Folder for an item the user sends to a section by hand.
    pub fn place(&self, area: usize, section: &str, it: &Item) -> String {
        let a = &self.areas[area];
        if section.is_empty() {
            return a.name.clone();
        }
        if self.product_area == Some(area) && self.products.iter().any(|p| p.0 == section) {
            return format!(r"{}\{}\{}", a.name, section, self.bucket(&self.look(it)));
        }
        format!(r"{}\{}", a.name, section)
    }

    /// The folder a verdict leads to, below the root. `month` fills the month of a container.
    pub fn dest(&self, v: &Verdict, month: &str) -> String {
        let mut s = self.areas[v.area].name.clone();
        for seg in &v.path {
            s.push('\\');
            s.push_str(match seg {
                Seg::Name(n) | Seg::Cont(n) => n,
                Seg::Month => month,
            });
        }
        s
    }

    // ---- reading a name ----------------------------------------------------------------

    fn look<'a>(&self, it: &'a Item<'a>) -> Look<'a> {
        let (stem, ext) = if it.is_dir { (it.name, String::new()) } else { split_ext(it.name) };
        let (stem, _) = strip_copy_mark(stem);
        let toks = [words(stem), whole_words(stem)];
        let mut grams = HashSet::with_capacity(toks[0].len() * GRAM);
        for (k, list) in toks.iter().enumerate() {
            // Most names read the same both ways.
            if k == 1 && list.len() == toks[0].len() {
                break;
            }
            for n in 1..=GRAM.min(list.len()) {
                for w in list.windows(n) {
                    let mut s = String::with_capacity(n * 8);
                    for (k, t) in w.iter().enumerate() {
                        if k > 0 {
                            s.push(' ');
                        }
                        s.push_str(&t.key);
                    }
                    grams.insert(s);
                }
            }
        }
        let mut l = Look {
            it,
            squashed: squash(stem),
            cont: containers(stem).into_iter().next(),
            invoice: has_invoice_serial(stem),
            snake: is_snake(stem),
            numeric: is_numeric_name(stem),
            toks,
            grams,
            ext,
            code: false,
            product: None,
            supplier: None,
        };
        l.code = self.code_exts.contains(&l.ext) || self.code_names.iter().any(|p| self.find(p, &l).is_some());
        l.product = self.products.iter().enumerate().find_map(|(i, (_, pats))| pats.iter().find_map(|p| self.find(p, &l)).map(|t| (i, t)));
        l.supplier =
            self.suppliers.iter().enumerate().find_map(|(i, (_, pats))| pats.iter().find_map(|p| self.find(p, &l)).map(|t| (i, t)));
        l
    }

    /// The words of the name that a pattern met, or None when it does not fit.
    fn find(&self, p: &Pattern, l: &Look) -> Option<String> {
        let mut seen = String::new();
        for piece in &p.0 {
            let hit = match piece {
                Piece::Words { keys, start, end, quick } => {
                    if quick.as_ref().is_some_and(|q| !l.grams.contains(q)) || keys.is_empty() {
                        return None;
                    }
                    let n = keys.len();
                    l.toks.iter().filter(|toks| toks.len() >= n).find_map(|toks| {
                        let at = (0..=toks.len() - n).find(|&i| {
                            (!*start || i == 0)
                                && (!*end || i + n == toks.len())
                                && keys.iter().zip(&toks[i..]).all(|(k, t)| {
                                    if k == "#" {
                                        t.key.bytes().all(|b| b.is_ascii_digit())
                                    } else {
                                        *k == t.key
                                    }
                                })
                        })?;
                        Some(toks[at..at + n].iter().map(|t| t.raw.as_str()).collect::<Vec<_>>().join(" "))
                    })?
                }
                Piece::Inside(s) => {
                    if s.is_empty() || !l.squashed.contains(s.as_str()) {
                        return None;
                    }
                    s.clone()
                }
                Piece::Exact(s) => l.toks[0].iter().find(|t| t.raw == *s)?.raw.clone(),
                Piece::Ext(e) => {
                    if l.it.is_dir || l.ext != *e {
                        return None;
                    }
                    String::new()
                }
                Piece::Class(c) => {
                    if !self.in_class(c, l) {
                        return None;
                    }
                    String::new()
                }
            };
            if seen.is_empty() {
                seen = hit;
            }
        }
        Some(seen)
    }

    fn in_class(&self, class: &str, l: &Look) -> bool {
        match class {
            "thu-muc" => l.it.is_dir,
            "ma" => l.code,
            _ => !l.it.is_dir && self.classes.get(class).is_some_and(|c| c.contains(&l.ext)),
        }
    }

    fn ext_fits(&self, e: &str, l: &Look) -> bool {
        match e.strip_prefix('@') {
            Some(class) => self.in_class(class, l),
            None => !l.it.is_dir && l.ext == e,
        }
    }

    /// Does the condition hold? The reasons a user can follow are added to `why`.
    fn check(&self, c: &Cond, l: &Look, why: &mut Vec<String>) -> bool {
        let flag = |want: Option<bool>, have: bool| want.is_none_or(|w| w == have);
        if !flag(c.cont, l.cont.is_some())
            || !flag(c.invoice, l.invoice)
            || !flag(c.code, l.code)
            || !flag(c.snake, l.snake)
            || !flag(c.numeric, l.numeric)
            || !flag(c.product, l.product.is_some())
            || !flag(c.supplier, l.supplier.is_some())
        {
            return false;
        }
        let mut said = Vec::new();
        if c.cont == Some(true) {
            said.push(format!("tên có số cont {}", l.cont.as_deref().unwrap_or("")));
        }
        if c.invoice == Some(true) {
            said.push("tên có ký hiệu hoá đơn điện tử".to_owned());
        }
        if c.product == Some(true) {
            let (i, word) = l.product.as_ref().expect("checked above");
            said.push(format!("tên có \"{word}\" của sản phẩm {}", self.products[*i].0));
        }
        if c.supplier == Some(true) {
            let (i, _) = l.supplier.as_ref().expect("checked above");
            said.push(format!("tên có nhà cung cấp {}", self.suppliers[*i].0));
        }
        if !c.names.is_empty() {
            match c.names.iter().find_map(|p| self.find(p, l)) {
                Some(word) if word.is_empty() => {}
                Some(word) => said.push(format!("tên có chữ \"{word}\"")),
                None => return false,
            }
        }
        if !c.hosts.is_empty() {
            let hit = [l.it.host, l.it.server].into_iter().find(|h| !h.is_empty() && c.hosts.iter().any(|p| host_fits(p, h)));
            match hit {
                Some(h) => said.push(format!("tải từ {h}")),
                None => return false,
            }
        }
        if !c.packs.is_empty() {
            match l.it.pack.filter(|p| c.packs.iter().any(|x| x == p)) {
                Some(p) => said.push(format!("trong gói có {}", pack_words(p))),
                None => return false,
            }
        }
        if !c.exts.is_empty() && !c.exts.iter().any(|e| self.ext_fits(e, l)) {
            return false;
        }
        if c.none.iter().any(|n| self.check(n, l, &mut Vec::new())) {
            return false;
        }
        for a in &c.also {
            if !self.check(a, l, &mut said) {
                return false;
            }
        }
        if c.snake == Some(true) {
            said.push("tên kiểu gói làm app (chữ hoa nối gạch dưới)".to_owned());
        }
        if c.numeric == Some(true) {
            said.push("tên toàn số".to_owned());
        }
        if c.code == Some(true) {
            said.push("là tệp mã".to_owned());
        }
        // The kind of file is only worth a word when it is all the rule went by.
        if said.is_empty() && !c.exts.is_empty() {
            said.push(if l.it.is_dir {
                "là thư mục".to_owned()
            } else if l.ext.is_empty() {
                "tệp không có đuôi".to_owned()
            } else {
                format!("là tệp .{}", l.ext)
            });
        }
        why.append(&mut said);
        true
    }

    /// Section of a product: builds, source, hand-over papers or pictures of the interface.
    fn bucket(&self, l: &Look) -> String {
        self.buckets
            .iter()
            .find(|(_, c)| self.check(c, l, &mut Vec::new()))
            .map_or_else(|| self.bucket_default.clone(), |(name, _)| name.clone())
    }

    fn section(&self, area: usize, l: &Look) -> Option<String> {
        let by_rule = self.splits[area].iter().find(|(_, c)| self.check(c, l, &mut Vec::new())).map(|(name, _)| name.clone());
        by_rule.or_else(|| Some(self.areas[area].default.clone()).filter(|d| !d.is_empty()))
    }

    fn wait(&self, sure: u8, why: String) -> Verdict {
        Verdict { area: self.waiting(), path: Vec::new(), sure, why, rule: String::new(), cont: None, product: None, supplier: None }
    }

    /// Weighs every rule and lets the surest decide.
    pub fn classify(&self, it: &Item) -> Verdict {
        self.judge(&self.look(it))
    }

    fn judge(&self, l: &Look) -> Verdict {
        let mut best: Option<(&Rule, Vec<String>)> = None;
        for r in &self.rules {
            if best.as_ref().is_some_and(|b| b.0.sure >= r.sure) {
                continue;
            }
            let mut why = Vec::new();
            if self.check(&r.when, l, &mut why) {
                best = Some((r, why));
            }
        }
        let Some((r, why)) = best else { return self.wait(0, "chưa có luật nào khớp với tên này".to_owned()) };
        let why = why.join(", ");
        if r.sure < self.threshold {
            return self.wait(r.sure, format!("chưa đủ chắc: có thể thuộc {} ({why})", self.areas[r.area].name));
        }
        let product = l.product.as_ref().map(|p| self.products[p.0].0.clone());
        let supplier = l.supplier.as_ref().map(|s| self.suppliers[s.0].0.clone());
        let mut path = Vec::new();
        let mut named = false;
        for p in &r.path {
            match p {
                Part::Text(t) => path.push(Seg::Name(t.clone())),
                Part::Month => path.push(Seg::Month),
                Part::Cont => path.push(Seg::Cont(l.cont.clone().unwrap_or_default())),
                Part::Product => {
                    named = true;
                    path.push(Seg::Name(product.clone().unwrap_or_default()));
                }
                Part::Bucket => path.push(Seg::Name(self.bucket(l))),
            }
        }
        if path.is_empty() {
            path.extend(self.section(r.area, l).map(Seg::Name));
        }
        let uses_cont = r.path.contains(&Part::Cont);
        Verdict {
            area: r.area,
            path,
            sure: r.sure,
            why,
            rule: r.name.clone(),
            cont: l.cont.clone().filter(|_| uses_cont),
            product: product.filter(|_| named),
            supplier,
        }
    }

    /// A folder goes by its own name. When that says too little, by what most of the files
    /// right inside it are. It is never taken apart.
    pub fn classify_dir(&self, it: &Item, inside: &[Inner]) -> Verdict {
        let own = self.classify(it);
        if !self.is_waiting(&own) || inside.is_empty() {
            return own;
        }
        let verdicts: Vec<Verdict> =
            inside.iter().map(|c| self.classify(&Item { name: &c.name, is_dir: c.is_dir, ..Default::default() })).collect();
        let mut per: HashMap<usize, usize> = HashMap::new();
        for v in verdicts.iter().filter(|v| !self.is_waiting(v)) {
            *per.entry(v.area).or_insert(0) += 1;
        }
        let Some((&area, &n)) = per.iter().max_by_key(|(a, n)| (**n, std::cmp::Reverse(**a))) else { return own };
        if n * 5 < inside.len() * 3 || (n < 2 && inside.len() > 1) {
            return own;
        }
        let members: Vec<&Verdict> = verdicts.iter().filter(|v| v.area == area).collect();
        let all_same = |f: &dyn Fn(&Verdict) -> Option<String>| {
            let first = f(members[0])?;
            members.iter().all(|m| f(m).as_ref() == Some(&first)).then_some(first)
        };
        let l = self.look(it);
        let cont = all_same(&|v| v.cont.clone());
        let product = all_same(&|v| v.product.clone());
        let path = if cont.is_some() {
            members[0].path.clone()
        } else if let Some(p) = &product {
            vec![Seg::Name(p.clone()), Seg::Name(self.bucket(&l))]
        } else {
            // The section most of them share, else the one the folder's own name points at.
            let mut count: HashMap<&Vec<Seg>, usize> = HashMap::new();
            for m in &members {
                *count.entry(&m.path).or_insert(0) += 1;
            }
            let fixed = |p: &Vec<Seg>| p.iter().all(|s| matches!(s, Seg::Name(_)));
            let top =
                count.into_iter().filter(|(p, c)| c * 2 >= members.len() && fixed(p)).max_by_key(|(p, c)| (*c, std::cmp::Reverse(p.len())));
            top.map(|(p, _)| p.clone()).unwrap_or_else(|| self.section(area, &l).map(Seg::Name).into_iter().collect())
        };
        Verdict {
            area,
            path,
            sure: self.threshold.max(65),
            why: format!("{n}/{} mục bên trong thuộc {}", inside.len(), self.areas[area].name),
            rule: "theo ruột thư mục".to_owned(),
            cont,
            product,
            supplier: all_same(&|v| v.supplier.clone()),
        }
    }
}

fn host_fits(pattern: &str, host: &str) -> bool {
    match pattern.strip_prefix('~') {
        Some(part) => host.contains(part),
        None => host == pattern || host.strip_suffix(pattern).is_some_and(|rest| rest.ends_with('.')),
    }
}

fn pack_words(label: &str) -> &str {
    match label {
        "skills" => "SKILL.md",
        "mcp" => "cấu hình MCP",
        "prompts" => "prompt",
        "models" => "tệp mô hình",
        "code" => "mã nguồn",
        "installer" => "bộ cài",
        "image" | "design" => "toàn ảnh",
        "video" => "toàn video",
        "audio" => "toàn âm thanh",
        "fonts" => "toàn font chữ",
        "invoice" => "toàn hoá đơn",
        "contract" => "toàn hợp đồng",
        "report" | "quote" => "toàn báo cáo, báo giá",
        other => other,
    }
}

fn colour(text: &str) -> Result<u32, String> {
    let hex = text.trim().trim_start_matches('#');
    u32::from_str_radix(hex, 16).ok().filter(|_| hex.len() == 6).ok_or_else(|| format!("màu \"{text}\" phải có dạng #rrggbb"))
}

fn compile(raw: Raw) -> Result<Book, String> {
    if raw.mang.is_empty() || !raw.mang.iter().any(|a| a.id == WAITING) {
        return Err(format!("thiếu mảng \"{WAITING}\""));
    }
    let clean = |name: &str| -> Result<String, String> {
        let s = safe_folder_name(name);
        if s.is_empty() || s != name.trim() {
            return Err(format!("\"{name}\" không dùng làm tên thư mục được"));
        }
        Ok(s)
    };
    let mut areas = Vec::new();
    let mut splits = Vec::new();
    for a in &raw.mang {
        if a.id.is_empty() || areas.iter().any(|x: &Area| x.id == a.id) {
            return Err(format!("mảng \"{}\" thiếu id hoặc trùng id", a.ten));
        }
        let subs: Vec<String> = a.con.iter().map(|s| clean(s)).collect::<Result<_, _>>()?;
        let known = |s: &str| subs.iter().any(|x| x == s);
        if !a.mac_dinh.is_empty() && !known(&a.mac_dinh) {
            return Err(format!("mảng \"{}\": mục mặc định \"{}\" không có trong danh sách con", a.ten, a.mac_dinh));
        }
        if let Some(s) = a.chia.iter().find(|s| !known(&s.ve)) {
            return Err(format!("mảng \"{}\": \"{}\" không có trong danh sách con", a.ten, s.ve));
        }
        splits.push(a.chia.iter().map(|s| (s.ve.clone(), Cond::from(&s.khi))).collect());
        areas.push(Area {
            id: a.id.clone(),
            name: clean(&a.ten)?,
            color: colour(&a.mau)?,
            dark: if a.toi.is_empty() { colour(&a.mau)? } else { colour(&a.toi)? },
            glyph: a.hinh.clone(),
            subs,
            default: a.mac_dinh.clone(),
        });
    }
    let named = |list: &[Named]| -> Result<Vec<(String, Vec<Pattern>)>, String> {
        list.iter().map(|n| Ok((clean(&n.ten)?, n.nhan.iter().map(|p| Pattern::parse(p)).collect()))).collect()
    };
    let products = named(&raw.san_pham)?;
    let mut rules = Vec::new();
    let mut product_area = None;
    for r in &raw.luat {
        let mut parts = r.ve.split('/');
        let id = parts.next().unwrap_or("");
        let area = areas.iter().position(|a| a.id == id).ok_or_else(|| format!("luật \"{}\": không có mảng \"{id}\"", r.ten))?;
        let mut path = Vec::new();
        for (k, p) in parts.enumerate() {
            path.push(match p {
                "{thang}" => Part::Month,
                "{cont}" => Part::Cont,
                "{sp}" => Part::Product,
                "{loai}" => Part::Bucket,
                text => {
                    // The tree is fixed: a rule may only name a section its area lists.
                    if k == 0 && !areas[area].subs.iter().any(|s| s == text) {
                        return Err(format!("luật \"{}\": \"{text}\" không phải mục con của {}", r.ten, areas[area].name));
                    }
                    Part::Text(clean(text)?)
                }
            });
        }
        if path.contains(&Part::Product) {
            product_area.get_or_insert(area);
        }
        rules.push(Rule { name: r.ten.clone(), when: Cond::from(&r.khi), area, path, sure: r.chac.min(100) });
    }
    Ok(Book {
        threshold: raw.nguong.unwrap_or(60).min(100),
        keep: raw.giu_ban.unwrap_or(3).max(1),
        release: clean(raw.ban_cai.as_deref().unwrap_or("Bản cài"))?,
        old: clean(raw.ban_cu.as_deref().unwrap_or("Bản cũ"))?,
        areas,
        splits,
        classes: raw.nhom_duoi.into_iter().map(|(k, v)| (k, v.into_iter().map(|e| e.to_lowercase()).collect())).collect(),
        code_exts: raw.ma.duoi.iter().map(|e| e.to_lowercase()).collect(),
        code_names: raw.ma.nhan.iter().map(|p| Pattern::parse(p)).collect(),
        products,
        buckets: raw.loai_san_pham.iter().map(|s| Ok((clean(&s.ve)?, Cond::from(&s.khi)))).collect::<Result<_, String>>()?,
        bucket_default: clean(raw.loai_mac_dinh.as_deref().unwrap_or("Mã nguồn"))?,
        suppliers: named(&raw.nha_cung_cap)?,
        rules,
        product_area,
        legacy: raw.thu_muc_cu.iter().map(|s| fold(s)).collect(),
        inboxes: raw.hop_den.iter().map(|s| fold(s)).collect(),
        chats: raw.app_chat.iter().map(|s| fold(s)).collect(),
        note: None,
    })
}

// ---- signals that are standards rather than vocabulary -------------------------------------

/// Is this an ISO 6346 container number: owner code, equipment category U, J or Z, six digits
/// and a check digit that fits?
pub fn iso6346(code: &str) -> bool {
    let b = code.as_bytes();
    if b.len() != 11
        || !b[..4].iter().all(u8::is_ascii_uppercase)
        || !b[4..].iter().all(u8::is_ascii_digit)
        || !matches!(b[3], b'U' | b'J' | b'Z')
    {
        return false;
    }
    // A is 10; multiples of eleven are skipped, so B is 12 and L is 23.
    let letter = |c: u8| -> u32 {
        let mut n = 10;
        for _ in 0..(c - b'A') {
            n += 1;
            if n % 11 == 0 {
                n += 1;
            }
        }
        n
    };
    let sum: u32 = b[..10].iter().enumerate().map(|(i, &c)| (if c.is_ascii_digit() { (c - b'0') as u32 } else { letter(c) }) << i).sum();
    (sum % 11) % 10 == (b[10] - b'0') as u32
}

/// Container numbers in a name, in the order they appear. One space, dash or underscore may
/// stand between the letters and the digits.
pub fn containers(name: &str) -> Vec<String> {
    let up: Vec<char> = name.chars().map(|c| c.to_ascii_uppercase()).collect();
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while i + 11 <= up.len() {
        let letters = up[i..i + 4].iter().all(char::is_ascii_uppercase) && (i == 0 || !up[i - 1].is_alphabetic());
        if !letters {
            i += 1;
            continue;
        }
        let gap = usize::from(matches!(up[i + 4], ' ' | '-' | '_'));
        let from = i + 4 + gap;
        if from + 7 <= up.len()
            && up[from..from + 7].iter().all(char::is_ascii_digit)
            && up.get(from + 7).is_none_or(|c| !c.is_ascii_digit())
        {
            let code: String = up[i..i + 4].iter().chain(&up[from..from + 7]).collect();
            if iso6346(&code) && !out.contains(&code) {
                out.push(code);
            }
            i = from + 7;
        } else {
            i += 1;
        }
    }
    out
}

/// The serial of a Vietnamese e-invoice: an optional form number 1 to 6, C or K, the year, one
/// letter for the kind of invoice and two the seller chooses, as in 1C26TAA.
fn has_invoice_serial(name: &str) -> bool {
    let b: Vec<u8> = name.bytes().map(|c| c.to_ascii_uppercase()).collect();
    (0..b.len()).any(|i| {
        if i > 0 && b[i - 1].is_ascii_alphanumeric() {
            return false;
        }
        let at = if matches!(b[i], b'1'..=b'6') { i + 1 } else { i };
        let Some(s) = b.get(at..at + 6) else { return false };
        matches!(s[0], b'C' | b'K')
            && s[1].is_ascii_digit()
            && s[2].is_ascii_digit()
            && matches!(s[3], b'T' | b'D' | b'L' | b'M' | b'N' | b'B' | b'G' | b'H')
            && s[4].is_ascii_uppercase()
            && s[5].is_ascii_uppercase()
            && b.get(at + 6).is_none_or(|c| !c.is_ascii_alphanumeric())
    })
}

/// CAPITALS_JOINED_BY_UNDERSCORES with three parts or more.
fn is_snake(stem: &str) -> bool {
    let parts: Vec<&str> = stem.split('_').collect();
    parts.len() >= 3
        && stem.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || matches!(c, '_' | '-' | '.'))
        && parts.iter().filter(|p| p.chars().any(|c| c.is_ascii_uppercase())).count() >= 2
}

/// Only digits, hexadecimal letters and separators, with one run of thirteen digits or more:
/// the names chat apps give to what they save.
fn is_numeric_name(stem: &str) -> bool {
    let plain = stem.chars().all(|c| c.is_ascii_hexdigit() || matches!(c, '_' | '-' | ' ' | '.' | 'g' | 'n'));
    plain && stem.split(|c: char| !c.is_ascii_digit()).any(|run| run.len() >= 13)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn book() -> Book {
        sample()
    }
    fn file(name: &str) -> Item<'_> {
        Item { name, ..Default::default() }
    }
    fn from<'a>(name: &'a str, host: &'a str) -> Item<'a> {
        Item { name, host, ..Default::default() }
    }
    /// Folder an item would go to, with a fixed month.
    fn home(b: &Book, it: &Item) -> String {
        b.dest(&b.classify(it), "2026-12")
    }
    fn at(name: &str) -> String {
        home(&book(), &file(name))
    }

    #[test]
    fn container_numbers_need_the_right_check_digit() {
        // The textbook example and made-up owners with a digit worked out by hand.
        for ok in ["CSQU3054383", "TESU1002005", "DEMU7654322", "ABCU1234560", "XYZU0000017", "QWEJ5555551"] {
            assert!(iso6346(ok), "{ok}");
        }
        // One digit off, lowercase, wrong length, or a fourth letter that is no equipment category.
        for bad in ["CSQU3054384", "TESU1002006", "csqu3054383", "CSQU305438", "CSQA3054383", "ABCD1234567"] {
            assert!(!iso6346(bad), "{bad}");
        }
        assert_eq!(containers("BL_TESU1002005_Draft"), ["TESU1002005"]);
        assert_eq!(containers("ho so tesu 1002005 va DEMU-7654322, TESU1002005"), ["TESU1002005", "DEMU7654322"]);
        // Part of a longer word or a longer number is no container.
        assert!(containers("XTESU1002005").is_empty() && containers("TESU10020051").is_empty());
        assert!(containers("TESU1002006").is_empty());
    }

    #[test]
    fn a_container_number_files_by_container() {
        let b = book();
        let v = b.classify(&file("BL_TESU1002005_Draft.pdf"));
        assert_eq!(b.dest(&v, "2026-12"), r"Hồ sơ nhập khẩu\Theo cont\2026-12\TESU1002005");
        assert_eq!((v.sure, v.why.as_str(), v.cont.as_deref()), (95, "tên có số cont TESU1002005", Some("TESU1002005")));
        // A folder and an archive of the same papers go the same way.
        assert_eq!(
            home(&b, &Item { name: "HO_SO_DEMU7654322_HIEN_HANH", is_dir: true, ..Default::default() }),
            r"Hồ sơ nhập khẩu\Theo cont\2026-12\DEMU7654322"
        );
        assert_eq!(at("HO_SO_DEMU7654322_HIEN_HANH.zip"), r"Hồ sơ nhập khẩu\Theo cont\2026-12\DEMU7654322");
        // A wrong check digit is only a word.
        assert_eq!(at("TESU1002006.pdf"), "Chờ xếp");
    }

    #[test]
    fn document_keywords_count_only_as_whole_words() {
        let papers = r"Hồ sơ nhập khẩu\Chứng từ chưa rõ cont";
        for n in [
            "PI_10001-10002 MAU B_1.pdf",
            "PI10001.pdf",
            "123EX BL.PDF",
            "hc 2.pdf",
            "HC00001.pdf",
            "Draft CO.pdf",
            "CO.pdf",
            "Packing list 08.xls",
            "6 invoice 01_12_26.pdf",
            "PL VI_Vn.pdf",
            "B_L so 12.pdf",
        ] {
            assert_eq!(at(n), papers, "{n}");
        }
        // The same letters inside another word, or as an everyday Vietnamese word, say nothing.
        for n in [
            "capital.pdf",
            "Hop dong co phan.pdf",
            "Mau 17 Co Dau Chu Ky.docx",
            "tien-do-144.pdf",
            "Theo doi do be tong.pdf",
            "place.pdf",
            "blue.pdf",
        ] {
            assert_ne!(at(n), papers, "{n}");
        }
        assert_eq!(book().classify(&file("PI_10001.pdf")).why, "tên có chữ \"PI\"");
        // "PL" next to payment terms is the appendix of a contract.
        assert_eq!(at("PL thanh toán trả chậm.docx"), r"Công ty & giấy tờ\Hợp đồng");
    }

    #[test]
    fn program_code_never_lands_in_import_papers() {
        // The owner's own system is named NWD and handles containers and invoices all day.
        for n in [
            "NWD_FIX_TESU1002005_V2.zip",
            "NWD_HAI_MAU_SIGNATURE_V1_20261003.zip",
            "NWD_RELEASE_20260102030405_abc1234.zip",
            "nwd_invoice_parser.gs",
        ] {
            let d = at(n);
            assert!(d.starts_with(r"Hệ thống & App\Northwind Docs"), "{n}: {d}");
        }
        // Code about an invoice is still code.
        for n in ["BL_PL_weight_compare.gs", "invoice_manifest.json", "HF1_MANIFEST_NOTES.md"] {
            assert!(!at(n).starts_with("Hồ sơ nhập khẩu"), "{n}: {}", at(n));
        }
    }

    #[test]
    fn the_site_a_file_came_from_is_a_signal() {
        let b = book();
        let go = |name: &str, host: &str| home(&b, &from(name, host));
        assert_eq!(go("result.pdf", "hoso.northwind.example"), r"Hồ sơ nhập khẩu\Chứng từ chưa rõ cont");
        assert_eq!(go("schedule.pdf", "www.cma-cgm.com"), r"Hồ sơ nhập khẩu\Hãng tàu, biểu mẫu");
        assert_eq!(go("tai-lieu.pdf", "kyso.lucerne.example"), r"Công ty & giấy tờ\Hợp đồng");
        assert_eq!(go("pl015.pdf", "kyso.alpine.example"), r"Công ty & giấy tờ\Hợp đồng");
        assert_eq!(go("mau-so-04.docx", "dangkykinhdoanh.gov.vn"), r"Công ty & giấy tờ\Đăng ký kinh doanh, uỷ quyền");
        assert_eq!(go("MAU 03.docx", "csdl.dichvucong.gov.vn"), r"Công ty & giấy tờ\Đăng ký kinh doanh, uỷ quyền");
        assert_eq!(go("some-lib-main.zip", "codeload.github.com"), r"Hệ thống & App\Mã tham khảo");
        assert_eq!(go("dictionary.zip", "release-assets.githubusercontent.com"), r"Hệ thống & App\Mã tham khảo");
        // Code or a package from an assistant is the owner's work, product unknown.
        assert_eq!(go("TOOL_AUTOMATION_V1_2.gs", "chatgpt.com"), r"Hệ thống & App\Chưa rõ sản phẩm");
        assert_eq!(go("Bo_Script_V2_FINAL.zip", "claude.ai"), r"Hệ thống & App\Chưa rõ sản phẩm");
        // ...unless the name says which product.
        assert_eq!(go("acmetrans-main.zip", "codeload.github.com"), r"Hệ thống & App\AcmeTrans\Mã nguồn");
        assert_eq!(go("AcmeTrans-1.18.0-win-x64.zip", "release-assets.githubusercontent.com"), r"Hệ thống & App\AcmeTrans\Bản cài");
        // The server counts as well as the page.
        let v = b.classify(&Item { name: "x.pdf", host: "mail.google.com", server: "kyso.lucerne.example", ..Default::default() });
        assert_eq!((b.dest(&v, ""), v.why.as_str()), (r"Công ty & giấy tờ\Hợp đồng".to_owned(), "tải từ kyso.lucerne.example"));
        // A look-alike address is not the site.
        assert_eq!(go("x.pdf", "notkyso.lucerne.example.evil.example"), "Chờ xếp");
        assert!(
            host_fits("gov.vn", "motcua.haiphong.gov.vn") && !host_fits("gov.vn", "mygov.vn") && host_fits("~stripe", "files.stripe.com")
        );
    }

    #[test]
    fn products_have_their_own_sections() {
        for (n, d) in [
            ("AcmeTrans-1.19.0-win-x64-ban2.zip", r"AcmeTrans\Bản cài"),
            ("AcmeTranslator_0.9.1_x64-setup.exe", r"AcmeTrans\Bản cài"),
            ("acmetrans-1.2.0.patch", r"AcmeTrans\Mã nguồn"),
            ("ACME_INTERPRETER_V2_DEPLOY_SOURCE_2026-09-30.zip", r"AcmeTrans\Mã nguồn"),
            ("AcmeMeasure-android-0.3.apk", r"AcmeMeasure\Bản cài"),
            ("dnminh-care-1.5.0-setup.exe", r"DNMINH Care\Bản cài"),
            ("LuaDock-source-20260101.zip", r"Lụa Dock\Mã nguồn"),
            ("ai-workspace-update.zip", r"AI Workspace\Mã nguồn"),
            ("SOQUY_JSON_RUNNER_V0100_12_BOT_CREATE_HOTFIX.zip", r"Northwind Sổ quỹ\Mã nguồn"),
            ("HUONG_DAN_VIEW_BOT_MENU_SOQUY_V18_3.docx", r"Northwind Sổ quỹ\Bàn giao"),
            ("NWD_UI09_Demo_05_Mobile_Detail.png", r"Northwind Docs\Giao diện"),
            ("NWD_DOCUMENT_CENTER_V3_6_3_PHASE_7A_SOQUY_ASSIGNMENT.zip", r"Northwind Docs\Mã nguồn"),
            ("Fabrikam_Site_Flatsome_child.zip", r"Fabrikam website\Mã nguồn"),
            ("HOA_SEN_WEBSITE_V15_PRODUCTION_POLISH.zip", r"Hoa Sen POS\Mã nguồn"),
            ("HOASENPOS-BAN-GIAO-PHIEN-DIEU-PHOI-2026-12-09.md", r"Hoa Sen POS\Bàn giao"),
            ("CHECKPOINT-TOI-UU-HOA-SEN-2026-12-04.md", r"Hoa Sen POS\Bàn giao"),
        ] {
            assert_eq!(at(n), format!(r"Hệ thống & App\{d}"), "{n}");
        }
        let b = book();
        let v = b.classify(&file("AcmeTrans-1.19.0-win-x64-ban2.zip"));
        assert_eq!((v.product.as_deref(), v.sure), (Some("AcmeTrans"), 93));
        assert_eq!(v.why, "tên có \"acmetrans\" của sản phẩm AcmeTrans");
        // A folder of a build is a build.
        assert_eq!(home(&b, &Item { name: "AcmeTrans-ipa (12)", is_dir: true, ..Default::default() }), r"Hệ thống & App\AcmeTrans\Bản cài");
    }

    #[test]
    fn the_shop_and_the_software_made_for_it_are_two_things() {
        for (n, d) in [
            ("Hop_dong_Hoa_Sen_Ben_Do_Final.docx", r"Hoa Sen\Hợp đồng, giấy tờ"),
            ("Hoa_Sen_So_thu_mua_2_lien_A4.pdf", r"Hoa Sen\Sổ sách, hoá đơn"),
            ("HoaSen_BangGia_BanLe_15-11-2026.xlsx", r"Hoa Sen\Sổ sách, hoá đơn"),
            ("HoaSen_AnhSanPham_HoaQua.zip", r"Hoa Sen\Ảnh sản phẩm"),
            ("HoaSen_A5_BanIn_SatMauGoc.pdf", r"Hoa Sen\Thiết kế, in ấn"),
            ("bao-cao-logo-hoa-sen.pdf", r"Hoa Sen\Thiết kế, in ấn"),
            ("Hoa_Sen_Huong_dan_su_dung_so.pdf", r"Hoa Sen\Kế hoạch, hướng dẫn"),
            ("Mặt tiền Hoa Sen với gỗ nâu đỏ.png", r"Hoa Sen\Thiết kế, in ấn"),
            ("Hoa-Sen-Ke-toan-6Pro.zip", r"Hệ thống & App\Hoa Sen POS\Mã nguồn"),
            ("HOASEN_MULTI_WAREHOUSE_ARCH_ADDENDUM.md", r"Hệ thống & App\Hoa Sen POS\Bàn giao"),
        ] {
            assert_eq!(at(n), d, "{n}");
        }
    }

    #[test]
    fn assistants_work_that_belongs_to_no_product() {
        let b = book();
        for (n, d) in [
            ("PROMPT_CAI_DAT_CLAUDE.txt", "Prompts"),
            ("brainstorming.skill", "Skills"),
            ("marketing-skills-main.zip", "Skills"),
            ("thu-vien.plugin", "MCP, plugin"),
            ("github-mcp-server-2.3.0.rar", "MCP, plugin"),
            ("llama-3-q4.gguf", "Mô hình"),
            ("ChatGPT Image 15_30_05 18 thg 9, 2026.png", "Hội thoại, ảnh AI tạo"),
            ("Gemini_Generated_Image_abcdef.png", "Hội thoại, ảnh AI tạo"),
            ("ChatGPT-Toi uu cong cu-20260831-1005.json", "Hội thoại, ảnh AI tạo"),
        ] {
            assert_eq!(at(n), format!(r"AI\{d}"), "{n}");
        }
        // What an archive holds says more than its name.
        let pack = |label| home(&b, &Item { name: "goi-la.zip", pack: Some(label), ..Default::default() });
        assert_eq!(pack("skills"), r"AI\Skills");
        assert_eq!(pack("mcp"), r"AI\MCP, plugin");
        assert_eq!(pack("models"), r"AI\Mô hình");
        assert_eq!(pack("code"), r"Hệ thống & App\Chưa rõ sản phẩm");
        assert_eq!(b.classify(&Item { name: "goi-la.zip", pack: Some("skills"), ..Default::default() }).why, "trong gói có SKILL.md");
        // A picture made on an assistant's page, with a name that says nothing.
        assert_eq!(home(&b, &from("hop-tao.png", "chatgpt.com")), r"AI\Hội thoại, ảnh AI tạo");
    }

    #[test]
    fn company_papers() {
        for (n, d) in [
            ("01.02.22 HĐXD Hạng mục A.pdf", "Hợp đồng"),
            ("PLHD01_0102_ABC.pdf", "Hợp đồng"),
            ("Contract-3-party.rtf", "Hợp đồng"),
            ("1C26TAB_00001234.pdf", "Hoá đơn, thuế"),
            ("1C26TAB_00001234.xml", "Hoá đơn, thuế"),
            ("C26TAB-00012345-ABC123.pdf", "Hoá đơn, thuế"),
            ("Receipt-1111-2222-3333.pdf", "Hoá đơn, thuế"),
            ("BC Chi Tiết Công Nợ Q1.pdf", "Công nợ, báo cáo"),
            ("Báo Cáo Thu Chi.xlsx", "Công nợ, báo cáo"),
            ("HO SO NANG LUC - ABC - 2022.pdf", "Hồ sơ thầu, năng lực"),
            ("Đơn dự thầu.pdf", "Hồ sơ thầu, năng lực"),
            ("DKKD Cty ABC.pdf", "Đăng ký kinh doanh, uỷ quyền"),
            ("Giay uy quyen.doc", "Đăng ký kinh doanh, uỷ quyền"),
        ] {
            assert_eq!(at(n), format!(r"Công ty & giấy tờ\{d}"), "{n}");
        }
        assert!(has_invoice_serial("1C26TAB_00001234") && has_invoice_serial("C26TAB-00012345") && has_invoice_serial("hd 2K25DAB"));
        assert!(
            !has_invoice_serial("ABC26TYY")
                && !has_invoice_serial("1C26TYYX")
                && !has_invoice_serial("C2TAA")
                && !has_invoice_serial("7C26TYY9")
        );
        // A bill for an online service is an invoice of the company, not a shipment.
        assert_eq!(home(&book(), &from("Invoice-ABCD1234-0001.pdf", "files.stripe.com")), r"Công ty & giấy tờ\Hoá đơn, thuế");
    }

    #[test]
    fn personal_papers_and_family() {
        assert_eq!(at("CCCD_Nguyen_Van_A_Scan_2_mat.pdf"), r"Cá nhân\Giấy tờ cá nhân");
        assert_eq!(at("giay-chung-nhan-ket-hon_mau.docx"), r"Cá nhân\Giấy tờ cá nhân");
        assert_eq!(at("GIA PHẢ DÒNG HỌ.docx"), r"Cá nhân\Gia đình");
    }

    #[test]
    fn installers_of_other_peoples_software() {
        for (n, d) in [
            ("ECUS5VNACCS2018Setup_SQL2008.exe", "Thuế, hải quan, chữ ký số"),
            ("itaxviewer2-9-3.exe", "Thuế, hải quan, chữ ký số"),
            ("htkk-v5-8-6.zip", "Thuế, hải quan, chữ ký số"),
            ("PDF-XChange Editor Plus 10.7.rar", "Văn phòng, PDF"),
            ("CapCut_1234567890_installer.exe", "Đồ hoạ, video"),
            ("rustdesk-1.5.5-x86_64.exe", "Tiện ích Windows"),
            ("cpu-z_2.08-en.exe", "Tiện ích Windows"),
            ("zalo-25.1.apk", "Điện thoại"),
            ("L1000_x64_Epson_driver.exe", "Driver, font"),
            ("dejavu-fonts-2.37.zip", "Driver, font"),
        ] {
            assert_eq!(at(n), format!(r"Phần mềm cài máy\{d}"), "{n}");
        }
        // A manual that mentions "setup" is a document; "redesign" does not contain a signing tool.
        assert!(!at("HUONG_DAN_SETUP_VIEW.docx").starts_with("Phần mềm"));
        assert!(!at("HOME_V1_2_REDESIGN_PACKAGE.zip").starts_with("Phần mềm"));
    }

    #[test]
    fn pictures_sound_and_film() {
        for (n, d) in [
            ("Screenshot 2026-12-01 101500.png", "Ảnh chụp màn hình"),
            ("screencapture-example-com-2026-11-11.png", "Ảnh chụp màn hình"),
            ("1700000000001_1111111111111111111_abcdef0123456789.jpg", "Ảnh từ Zalo, Telegram"),
            ("photo_2024-04-11_23-31-07.jpg", "Ảnh từ Zalo, Telegram"),
            ("111111111_222222222222222_3333333333333333333_n.jpg", "Ảnh từ Zalo, Telegram"),
            ("20240411_233107.jpg", "Ảnh khác"),
            ("wallpaper-5k.jpg", "Ảnh khác"),
            ("ban-ve.dwg", "Ảnh khác"),
            ("clip-ky-niem.mp4", "Video"),
            ("ghi-am.m4a", "Âm thanh"),
        ] {
            assert_eq!(at(n), format!(r"Ảnh, Video\{d}"), "{n}");
        }
        assert_eq!(home(&book(), &from("a1b2c3d4.jpg", "web.whatsapp.com")), r"Ảnh, Video\Ảnh từ Zalo, Telegram");
    }

    #[test]
    fn what_no_rule_is_sure_about_waits() {
        let b = book();
        for n in ["SKM_C25026010112000.pdf", "result.pdf", "2024-01-02 03-04-05.docx", "tai-lieu-moi", "x.qqq"] {
            let v = b.classify(&file(n));
            assert!(b.is_waiting(&v), "{n}");
            assert_eq!(b.dest(&v, ""), "Chờ xếp", "{n}");
        }
        assert_eq!(b.classify(&file("result.pdf")).why, "chưa có luật nào khớp với tên này");
        // A stricter book turns a weak match into a suggestion.
        let strict = Book::with(Some(r#"{"nguong": 75}"#));
        let v = strict.classify(&file("PI_10001.pdf"));
        assert!(strict.is_waiting(&v));
        assert_eq!((v.sure, v.why.as_str()), (68, "chưa đủ chắc: có thể thuộc Hồ sơ nhập khẩu (tên có chữ \"PI\")"));
    }

    #[test]
    fn a_folder_goes_by_its_name_or_by_most_of_what_it_holds() {
        let b = book();
        let dir = |name| Item { name, is_dir: true, ..Default::default() };
        let inner = |names: &[&str]| names.iter().map(|n| Inner { name: (*n).to_owned(), is_dir: false }).collect::<Vec<_>>();
        // The name is enough.
        let v = b.classify_dir(&dir("HOA_SEN_WEBSITE_V16_PRODUCT_SHOWCASE"), &inner(&["a.jpg", "b.jpg"]));
        assert_eq!(b.dest(&v, ""), r"Hệ thống & App\Hoa Sen POS\Mã nguồn");
        // The name says nothing; four of five files are papers of one container.
        let v = b.classify_dir(
            &dir("New folder (2)"),
            &inner(&["BL_TESU1002005.pdf", "PL TESU1002005.pdf", "INV-TESU1002005.pdf", "HC TESU1002005.pdf", "ghi chu.txt"]),
        );
        assert_eq!(b.dest(&v, "2026-11"), r"Hồ sơ nhập khẩu\Theo cont\2026-11\TESU1002005");
        assert_eq!((v.why.as_str(), v.cont.as_deref()), ("4/5 mục bên trong thuộc Hồ sơ nhập khẩu", Some("TESU1002005")));
        // Papers of several containers stay one block, without a container of their own.
        let v = b.classify_dir(&dir("goi 3"), &inner(&["BL_TESU1002005.pdf", "BL_DEMU7654322.pdf", "invoice.pdf"]));
        assert_eq!(b.dest(&v, ""), r"Hồ sơ nhập khẩu\Chứng từ chưa rõ cont");
        // Pictures.
        let v = b.classify_dir(&dir("abc"), &inner(&["1.jpg", "2.jpg", "3.png", "ghi-chu.txt"]));
        assert_eq!(b.dest(&v, ""), r"Ảnh, Video\Ảnh khác");
        // A mixed bag waits, whole.
        let v = b.classify_dir(&dir("abc"), &inner(&["1.jpg", "hop dong.pdf", "x.qqq", "y.qqq"]));
        assert!(b.is_waiting(&v));
        assert!(b.is_waiting(&b.classify_dir(&dir("abc"), &[])));
    }

    #[test]
    fn a_name_that_says_little_is_not_stretched_into_a_guess() {
        let b = book();
        let go = |name: &str, host: &str| home(&b, &from(name, host));
        // A spreadsheet is a file type, not a kind of work: without a telling word it waits,
        // and the weak rule is offered as a hint.
        for n in ["du-lieu-tho.xlsx", "Bang vao du lieu.xlsx", "usage_2026-08-10.csv", "Ke hoach thang 3.docx", "Danh sach nhan vien.xlsx"]
        {
            assert_eq!(at(n), "Chờ xếp", "{n}");
        }
        assert_eq!(b.classify(&file("du-lieu-tho.xlsx")).why, "chưa đủ chắc: có thể thuộc Công ty & giấy tờ (là tệp .xlsx)");
        assert_eq!(go("Bang theo doi.xlsx", "doc-0a-1b-sheets.googleusercontent.com"), "Chờ xếp");
        assert_eq!(at("Bao cao cong no quy 1.xlsx"), r"Công ty & giấy tờ\Công nợ, báo cáo");
        // "Manifest" on a picture is a screenshot of something, and "container" in the name of
        // a package is a word of software as often as of shipping.
        assert_eq!(at("app-manifest.png"), r"Ảnh, Video\Ảnh khác");
        assert_eq!(at("cargo manifest 12.pdf"), r"Hồ sơ nhập khẩu\Chứng từ chưa rõ cont");
        assert_eq!(at("CargoContainer_UI_PRO_PACKAGE.zip"), "Chờ xếp");
        assert_eq!(at("cont 2.pdf"), r"Hồ sơ nhập khẩu\Chứng từ chưa rõ cont");
        // An office's site says "paperwork" only for papers; a signing tool from the customs site is software.
        assert_eq!(go("123456789012.svg", "motcua.example.gov.vn"), r"Ảnh, Video\Ảnh khác");
        assert_eq!(go("ket-qua.pdf", "motcua.example.gov.vn"), r"Công ty & giấy tờ\Đăng ký kinh doanh, uỷ quyền");
        assert_eq!(go("eSign_v20260101.zip", "dksd.customs.gov.vn"), r"Phần mềm cài máy\Thuế, hải quan, chữ ký số");
        assert_eq!(go("Bieu thue 2026.xlsx", "www.customs.gov.vn"), r"Hồ sơ nhập khẩu\Hãng tàu, biểu mẫu");
        // Icons made for an app are part of that work, not a photo album.
        let pack = Item { name: "APP_ICON_SET_MAU_V2.zip", host: "chatgpt.com", pack: Some("image"), ..Default::default() };
        assert_eq!(home(&b, &pack), r"Hệ thống & App\Chưa rõ sản phẩm");
        assert_eq!(home(&b, &Item { name: "anh-di-choi.zip", pack: Some("image"), ..Default::default() }), r"Ảnh, Video\Ảnh khác");
        // A folder named after a screenshot tool holds screenshots, whatever they show.
        let shots: Vec<Inner> =
            ["screencapture-nwd-1.pdf", "screencapture-nwd-2.pdf"].iter().map(|n| Inner { name: (*n).to_owned(), is_dir: false }).collect();
        assert_eq!(
            b.dest(&b.classify_dir(&Item { name: "FireShot", is_dir: true, ..Default::default() }, &shots), ""),
            r"Ảnh, Video\Ảnh chụp màn hình"
        );
        assert_eq!(at("Adobe.Acrobat.XI.Pro.11.zip"), r"Phần mềm cài máy\Văn phòng, PDF");
        assert_eq!(at("Adobe Photoshop 2026.zip"), r"Phần mềm cài máy\Đồ hoạ, video");
        // The checksum of a release whose archive is gone is still part of that release.
        assert_eq!(at("NWD_RELEASE_20260102030405_abc1234.zip.sha256"), r"Hệ thống & App\Northwind Docs\Bản cài");
    }

    #[test]
    fn the_users_own_book_is_laid_over_the_built_in_one() {
        let user = r##"{
            "nguong": 60,
            "mang": [
                { "id": "ai", "ten": "Trợ lý AI" },
                { "id": "kho", "ten": "Kho lạnh", "mau": "#336699", "hinh": "doc", "con": ["Phiếu nhập"], "mac_dinh": "Phiếu nhập", "sau": "nhap-khau" }
            ],
            "san_pham": [{ "ten": "Sổ Quỹ", "nhan": ["~soquy", "so quy"] }],
            "nha_cung_cap": [{ "ten": "Bắc Hải", "nhan": ["bac hai"] }],
            "luat": [{ "ten": "kho lạnh", "khi": { "nhan": ["phieu nhap kho"] }, "ve": "kho", "chac": 90 }],
            "tat": ["bảng tính chưa rõ việc"]
        }"##;
        let b = Book::with(Some(user));
        assert_eq!(b.note, None);
        let go = |n: &str| home(&b, &file(n));
        assert_eq!(go("brainstorming.skill"), r"Trợ lý AI\Skills");
        assert_eq!(go("so-quy-1.2.0-setup.exe"), r"Hệ thống & App\Sổ Quỹ\Bản cài");
        assert_eq!(go("Phieu nhap kho 12.pdf"), r"Kho lạnh\Phiếu nhập");
        assert_eq!(b.classify(&file("Bac Hai gui chung tu.pdf")).supplier.as_deref(), Some("Bắc Hải"));
        assert_eq!(go("du-lieu-tho.xlsx"), "Chờ xếp");
        // The built-in rules are all still there; the new area stands where it asked to, and the
        // waiting area is still last.
        assert_eq!(go("BL_TESU1002005.pdf"), r"Hồ sơ nhập khẩu\Theo cont\2026-12\TESU1002005");
        assert_eq!((b.areas[1].id.as_str(), b.areas.last().unwrap().id.as_str()), ("kho", WAITING));
        assert!(b.sections(b.area("he-thong").unwrap()).starts_with(&["Sổ Quỹ".to_owned(), "DNMINH Care".to_owned()]));

        // A file that cannot be used changes nothing and says why.
        for bad in [
            "{oops",
            r#"{"luat":[{"ten":"x","ve":"khong-co/abc","chac":90}]}"#,
            r#"{"khong_biet": 1}"#,
            r#"{"mang":[{"id":"ai","ten":"A/I"}]}"#,
            r#"{"mang":[{"id":"moi","ten":"Mới"}]}"#,
        ] {
            let b = Book::with(Some(bad));
            assert!(b.note.as_deref().is_some_and(|n| n.starts_with("areas.json chưa dùng được")), "{bad}");
            assert_eq!(home(&b, &file("brainstorming.skill")), r"AI\Skills");
        }
        assert_eq!(Book::with(None).note, None);
        assert_eq!(Book::with(Some("  ")).note, None);
    }

    #[test]
    fn the_built_in_tree_is_fixed() {
        // Built in are the areas anyone has; a shop of one's own comes from the user's file.
        let b = Book::builtin();
        let names: Vec<&str> = b.areas.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(
            names,
            ["Hồ sơ nhập khẩu", "Hệ thống & App", "AI", "Công ty & giấy tờ", "Phần mềm cài máy", "Ảnh, Video", "Cá nhân", "Chờ xếp"]
        );
        let colours: Vec<u32> = b.areas.iter().map(|a| a.color).collect();
        assert_eq!(colours, [0x2f6fed, 0x7a4fe0, 0xe0489b, 0xc98a1b, 0x5f6b7a, 0xe8622c, 0x14a3a8, 0x8d8799]);
        assert_eq!(
            b.sections(b.area("he-thong").unwrap()),
            ["DNMINH Care", "Lụa Dock", "AI Workspace", "Mã tham khảo", "Chưa rõ sản phẩm"]
        );
        let with_shop: Vec<String> = book().areas.iter().map(|a| a.name.clone()).collect();
        assert_eq!((with_shop.len(), with_shop[1].as_str(), book().areas[1].color), (9, "Hoa Sen", 0x2e9e5b));
        let b = book();
        assert!(b.areas[b.waiting()].subs.is_empty());
        assert_eq!((b.threshold, b.keep, b.release.as_str(), b.old.as_str()), (60, 3, "Bản cài", "Bản cũ"));
        // No rule may be surer than a container number, and none may name a section outside the tree.
        assert!(b.rules.iter().all(|r| r.sure <= 95));
        for r in &b.rules {
            if let Some(Part::Text(t)) = r.path.first() {
                assert!(b.areas[r.area].subs.contains(t), "{}", r.name);
            }
        }
        // Folders earlier versions made, download folders and chat folders are recognised by name.
        assert!(b.is_legacy("File nén") && b.is_legacy("tài liệu") && b.is_legacy(r"Tài liệu\Bảng tính") && b.is_legacy(r"AI\MCP"));
        assert!(!b.is_legacy("Hồ sơ nhập khẩu") && !b.is_legacy(r"Hoa Sen\Ảnh sản phẩm") && !b.is_legacy(r"AI\Skills"));
        assert!(
            b.is_inbox_name("Chomre Download")
                && b.is_inbox_name("downloads")
                && b.is_inbox_name("Compressed")
                && !b.is_inbox_name("Download app")
        );
        assert!(b.is_chat("Telegram Desktop") && b.is_chat("zalo received files") && !b.is_chat("Telegram"));
        assert_eq!(b.area_of_folder("hoa sen"), b.area("hoa-sen"));
        // A hand-picked section of a product still sorts builds from source.
        let area = b.area("he-thong").unwrap();
        assert_eq!(b.place(area, "AcmeTrans", &file("ban-moi.apk")), r"Hệ thống & App\AcmeTrans\Bản cài");
        assert_eq!(b.place(area, "Mã tham khảo", &file("ban-moi.apk")), r"Hệ thống & App\Mã tham khảo");
        assert_eq!(b.place(b.waiting(), "", &file("x")), "Chờ xếp");
        assert_eq!(b.cont_home(), Some((r"Hồ sơ nhập khẩu\Theo cont".to_owned(), true)));
        assert_eq!(b.product_area(), b.area("he-thong"));
    }

    #[test]
    fn patterns() {
        let b = book();
        let hit = |pattern: &str, name: &str| b.find(&Pattern::parse(pattern), &b.look(&file(name)));
        assert_eq!(hit("hop dong", "Hợp Đồng thuê nhà.pdf").as_deref(), Some("Hợp Đồng"));
        assert_eq!(hit("kq #", "KQ002_SETTLEMENT.gs").as_deref(), Some("KQ 002"));
        assert_eq!(hit("^hf #", "HF11_SOURCE.zip").as_deref(), Some("HF 11"));
        assert_eq!(hit("^hf #", "NWD_HF11_SOURCE.zip"), None);
        assert_eq!(hit("main$", "some-lib-main (2).zip").as_deref(), Some("main"));
        assert_eq!(hit("main$", "main-street.zip"), None);
        assert_eq!(hit("~acmetrans", "Acme-Trans 1.19.zip").as_deref(), Some("acmetrans"));
        assert_eq!(hit("=CO", "Draft CO.pdf").as_deref(), Some("CO"));
        assert_eq!(hit("=CO", "Draft Co.pdf"), None);
        assert_eq!(hit("hoa sen + website", "Website cho Hoa Sen.zip").as_deref(), Some("Hoa Sen"));
        assert_eq!(hit("hoa sen + website", "Hoa Sen.zip"), None);
        assert_eq!(hit("ai check + .gs", "AI_Check_v12.gs").as_deref(), Some("AI Check"));
        assert_eq!(hit("ai check + .gs", "AI_Check_v12.pdf"), None);
        assert_eq!(hit("bao cao + @van-ban", "bao cao.pdf").as_deref(), Some("bao cao"));
        assert_eq!(hit("bao cao + @van-ban", "bao cao.png"), None);
        assert!(is_snake("BANG_MAU_V1_2_PRODUCTION_SCHEMA") && !is_snake("Thong_Tin_V18") && !is_snake("A_1") && !is_snake("2026_12_25"));
        assert!(
            is_numeric_name("1700000000001_1111111111111111111_abcdef01")
                && !is_numeric_name("20240411_233107")
                && !is_numeric_name("hop-dong-1700000008677")
        );
    }

    /// Runs the rules over a list of real names kept outside the repository, to compare with
    /// earlier results. `DNMINH_CARE_NAMES` is a JSON list of [name, is_dir, place, host, size];
    /// the answers go to `DNMINH_CARE_NAMES_OUT`.
    #[test]
    #[ignore = "needs a list of names from outside the repository"]
    fn real_names() {
        let (Ok(from), Ok(to)) = (std::env::var("DNMINH_CARE_NAMES"), std::env::var("DNMINH_CARE_NAMES_OUT")) else { return };
        let list: Vec<(String, bool, String, String, u64)> = serde_json::from_slice(&std::fs::read(from).unwrap()).unwrap();
        let b = Book::with(std::env::var("DNMINH_CARE_AREAS").ok().and_then(|p| std::fs::read_to_string(p).ok()).as_deref());
        let t = std::time::Instant::now();
        let out: Vec<serde_json::Value> = list
            .iter()
            .map(|(name, is_dir, place, host, _)| {
                let v = b.classify(&Item { name, is_dir: *is_dir, host, ..Default::default() });
                serde_json::json!({ "ten": name, "thu_muc": is_dir, "o": place, "trang": host, "mang": b.areas[v.area].name, "dich": b.dest(&v, "{thang}"), "chac": v.sure, "vi": v.why, "luat": v.rule })
            })
            .collect();
        println!("{} tên trong {:?}", list.len(), t.elapsed());
        std::fs::write(to, serde_json::to_vec(&out).unwrap()).unwrap();
    }

    #[test]
    fn five_thousand_names_take_well_under_two_seconds() {
        let b = book();
        let names: Vec<String> = (0..5000)
            .map(|i| match i % 5 {
                0 => format!("NWD_RELEASE_2026010203{i:04}_5e51cce.zip"),
                1 => format!("Hop dong thi cong so {i} giai doan 3.pdf"),
                2 => format!("170000000{i:04}_1111111111111111111_abcdef01.jpg"),
                3 => format!("PI_{i}-10002 MAU B_1.pdf"),
                _ => format!("tai lieu khong ro {i}.bin"),
            })
            .collect();
        let t = std::time::Instant::now();
        let waiting = names.iter().filter(|n| b.is_waiting(&b.classify(&from(n, "chatgpt.com")))).count();
        let took = t.elapsed();
        println!("5.000 tên: {took:?}");
        assert_eq!(waiting, 1000);
        // Debug builds run the same work many times slower.
        assert!(took.as_millis() < if cfg!(debug_assertions) { 10_000 } else { 2_000 }, "{took:?}");
    }
}
