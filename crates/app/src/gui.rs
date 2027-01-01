use crate::chat::{Chat, OpenFile};
use crate::lsp::{uri, Lsp};
use crate::web::{self, Kind, Spans, Suggestion};
use crate::markdown::CodeStyle;
use crate::typing::{self, Typed};
use crate::{config, explorer, jsdeps};
use patra_settings::PatraSettings;
use eframe::egui::{self, text::LayoutJob, Color32, FontId, Key, KeyboardShortcut, Modifiers, RichText, TextFormat};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const THEMES: [&str; 3] = [
    include_str!("../../../themes/one-dark-pro.json"),
    include_str!("../../../themes/one-light-pro.json"),
    include_str!("../../../themes/one-dark-pro-dimmed.json"),
];
const MAX_OPEN: u64 = 5 * 1024 * 1024;
const MAX_HIGHLIGHT: usize = 200 * 1024;
const KEYWORDS: &str = " as async await auto bool break case catch char class const continue def default defer do double echo elif else enum export extends false final float fn for from func function go if impl implements import in int interface let long match mod mut new nil None null package private protected pub public return self static struct super switch this throw trait true True False try type typedef use using var void while with yield SELECT FROM WHERE INSERT INTO UPDATE DELETE CREATE TABLE JOIN ON AND OR NOT ORDER BY GROUP ";

fn keywords(lang: &str) -> &'static str {
    match lang {
        "c" => "auto break case char const continue default define do double else enum extern float for if include int long return short signed sizeof static struct switch typedef union unsigned void volatile while printf scanf malloc free",
        "cpp" => "auto bool break case catch class const constexpr continue delete double else enum float for if include int namespace new nullptr private protected public return static std string struct switch template this throw try typename using vector virtual void while cout cin endl",
        "java" => "abstract boolean break byte case catch char class continue default double else extends final finally float for if implements import instanceof int interface long new package private protected public return static String super switch this throw throws try void while System println",
        "go" => "break case chan const continue default defer else fallthrough for func go goto if import interface map package range return select struct switch type var string error nil fmt Println Printf",
        "rust" => "as async await break const continue crate else enum extern false fn for if impl in let loop match mod move mut pub ref return self Self static struct super trait true type unsafe use where while String Vec Option Result Some None println format",
        "php" => "abstract array as break case catch class const continue declare default echo else elseif extends final finally fn for foreach function if implements include interface namespace new private protected public require return static switch throw trait try use while isset empty",
        "js" | "ts" | "tsx" => "async await break case catch class const continue default delete else export extends false finally for from function if import in instanceof interface let new null return static super switch this throw true try type typeof undefined var void while yield console log document window require module useState useEffect express",
        "python" => "and as assert async await break class continue def del elif else except False finally for from global if import in is lambda None nonlocal not or pass raise return True try while with yield print len range self",
        "sql" => "SELECT FROM WHERE INSERT INTO VALUES UPDATE SET DELETE CREATE TABLE ALTER DROP JOIN LEFT RIGHT INNER OUTER ON AND OR NOT NULL ORDER BY GROUP HAVING LIMIT DISTINCT PRIMARY KEY FOREIGN REFERENCES INTEGER VARCHAR COUNT SUM AVG",
        "html" => "html head body title meta link script style div span header footer nav main section article aside button input form label select option textarea table thead tbody img href src class placeholder type value DOCTYPE",
        "css" => "align-items background background-color border border-radius bottom box-shadow color cursor display flex flex-direction font-family font-size font-weight gap grid height justify-content left margin max-width opacity overflow padding position right text-align top transform transition width z-index",
        "json" => "true false null",
        _ => "",
    }
}

fn functions(lang: &str) -> &'static str {
    match lang {
        "c" => "printf fprintf sprintf snprintf scanf fscanf sscanf puts gets fgets fputs putchar getchar fopen fclose fread fwrite fseek ftell remove rename malloc calloc realloc free exit abort atoi atof strtol rand srand qsort bsearch abs strlen strcpy strncpy strcat strncat strcmp strncmp strchr strrchr strstr strtok memcpy memmove memset memcmp pow sqrt ceil floor round fabs time toupper tolower isdigit isalpha isspace",
        "cpp" => "sort stable_sort reverse find find_if count count_if accumulate max min max_element min_element swap unique lower_bound upper_bound binary_search next_permutation push_back pop_back emplace_back size empty clear insert erase begin end front back substr length getline to_string stoi stod make_pair make_shared make_unique move printf scanf abs sqrt pow",
        "java" => "println printf format length charAt substring indexOf equals equalsIgnoreCase contains split trim toUpperCase toLowerCase replace valueOf parseInt parseDouble add get set remove size isEmpty put containsKey keySet entrySet sort asList stream map filter collect forEach abs max min pow sqrt random nextInt nextLine hashCode toString",
        "go" => "len cap append make new copy delete close panic recover print println Println Printf Sprintf Errorf Scan Scanln Atoi Itoa ParseInt ParseFloat Split Join Contains Replace ToUpper ToLower TrimSpace HasPrefix HasSuffix Sort Ints Strings Slice Open Create ReadFile WriteFile Sleep Now HandleFunc ListenAndServe Marshal Unmarshal",
        "rust" => "len is_empty push pop insert remove contains iter iter_mut into_iter map filter collect fold sum count enumerate zip rev sort sort_by sort_by_key dedup reverse split trim parse to_string to_owned clone unwrap_or unwrap_or_default ok_or map_err and_then as_str as_ref chars lines join starts_with ends_with replace read_to_string write_all",
        "php" => "array_push array_pop array_shift array_unshift array_merge array_keys array_values array_map array_filter array_slice array_search array_sum in_array count sort rsort asort ksort usort implode explode strlen str_replace strpos substr strtolower strtoupper trim ucfirst ucwords number_format htmlspecialchars strip_tags md5 password_hash password_verify date time strtotime json_encode json_decode var_dump print_r intval header session_start session_destroy file_get_contents file_put_contents move_uploaded_file mysqli_connect mysqli_query mysqli_fetch_assoc mysqli_fetch_array mysqli_fetch_row mysqli_fetch_all mysqli_num_rows mysqli_affected_rows mysqli_insert_id mysqli_real_escape_string mysqli_prepare mysqli_stmt_bind_param mysqli_stmt_execute mysqli_stmt_get_result mysqli_error mysqli_connect_error mysqli_close isset empty die",
        "js" | "ts" | "tsx" => "log error warn sort reverse map filter reduce forEach find findIndex includes indexOf push pop shift unshift slice splice concat join split trim replace toUpperCase toLowerCase substring startsWith endsWith parseInt parseFloat toString toFixed stringify parse setTimeout setInterval clearTimeout fetch then catch getElementById querySelector querySelectorAll addEventListener createElement appendChild preventDefault keys values entries assign floor ceil round random max min abs listen get post put delete use send status json render",
        "python" => "print input len range int float str bool list dict set tuple type isinstance enumerate zip map filter sorted sort reversed reverse sum min max abs round pow open read readline readlines write close append extend insert remove pop index count join split strip replace lower upper startswith endswith find format keys values items get update any all chr ord help super",
        "sql" => "COUNT SUM AVG MIN MAX ROUND CONCAT SUBSTRING LENGTH UPPER LOWER TRIM REPLACE COALESCE NULLIF CAST NOW CURRENT_DATE DATE_TRUNC EXTRACT TO_CHAR ROW_NUMBER RANK DENSE_RANK STRING_AGG",
        "css" => "rgb rgba hsl var calc url linear-gradient radial-gradient translate translateX translateY rotate scale repeat minmax clamp",
        _ => "",
    }
}

fn is_word(c: char, lang: &str) -> bool { c.is_alphanumeric() || c == '_' || (matches!(lang, "css" | "html") && c == '-') }

/// Posisi byte dari indeks karakter.
fn byte_at(text: &str, chars: usize) -> usize { text.char_indices().nth(chars).map_or(text.len(), |(i, _)| i) }

fn prefix_at<'a>(text: &'a str, cursor: usize, lang: &str) -> &'a str {
    let head = &text[..byte_at(text, cursor)];
    let start = head.char_indices().rev().take_while(|&(_, c)| is_word(c, lang)).last().map_or(head.len(), |(i, _)| i);
    &head[start..]
}

/// Saran dari keyword bahasa dan kata yang sudah ada di dokumen.
fn suggest(text: &str, cursor: usize, lang: &str, force: bool) -> Vec<Suggestion> {
    let typed = prefix_at(text, cursor, lang);
    let prefix = typed.to_lowercase();
    if prefix.is_empty() && !force { return Vec::new(); }
    let replace = typed.chars().count();
    let mut seen = std::collections::HashSet::new();
    let words = if text.len() <= MAX_HIGHLIGHT { text } else { "" };
    let starts = |w: &str| w.to_lowercase().starts_with(&prefix);
    let mut out: Vec<String> = functions(lang).split_whitespace()
        .filter(|w| starts(w) && seen.insert(*w)).map(|w| format!("{w}()")).collect();
    out.extend(keywords(lang).split_whitespace().chain(words.split(|c: char| !is_word(c, lang)))
        .filter(|w| w.len() > 1 && starts(w) && w.to_lowercase() != prefix)
        .filter(|w| !w.starts_with(|c: char| c.is_ascii_digit()) && seen.insert(*w))
        .map(str::to_string));
    // Nama terpendek dulu, sehingga kecocokan persis berada di atas.
    out.sort_by_key(|w| w.trim_end_matches("()").len());
    out.truncate(12);
    out.into_iter().map(|w| item(w, replace)).collect()
}

fn item(word: String, replace: usize) -> Suggestion {
    let back = usize::from(word.ends_with("()"));
    Suggestion { label: word.clone(), insert: word, back, replace, enter: true }
}

/// Pilih sumber saran sesuai bahasa. `sources` berisi dokumen HTML/CSS yang terbuka.
fn completions(text: &str, cursor: usize, lang: &str, force: bool, sources: &[&str]) -> Vec<Suggestion> {
    let (head, after) = text.split_at(byte_at(text, cursor));
    match lang {
        "html" => web::suggest_html(head, after, sources, force)
            .unwrap_or_else(|script| suggest(script, script.chars().count(), "js", force)),
        "css" => web::suggest_css(head, after, sources, false, force),
        _ => suggest(text, cursor, lang, force),
    }
}

/// Gabungkan saran dari import/node_modules dengan saran kata biasa.
fn js_completions(index: &mut jsdeps::Index, dir: Option<&Path>, text: &str, cursor: usize, force: bool, others: Vec<Suggestion>) -> Vec<Suggestion> {
    let head = &text[..byte_at(text, cursor)];
    let prefix = prefix_at(text, cursor, "js");
    let lower = prefix.to_lowercase();
    let trigger = head.ends_with('.') || head.ends_with("{ ");
    if prefix.is_empty() && !force && !trigger || prefix.starts_with(|c: char| c.is_ascii_digit()) { return others; }
    let (member, mut symbols) = index.suggest(dir, text, head);
    if member && symbols.is_empty() { return others; }
    symbols.retain(|s| s.name.to_lowercase().starts_with(&lower) && s.name != prefix);
    symbols.sort_by_key(|s| (!s.function, s.name.len()));
    let braces = member && !head[..head.len() - prefix.len()].ends_with('.');
    let replace = prefix.chars().count();
    let mut out: Vec<Suggestion> = symbols.into_iter()
        .map(|s| item(if s.function && !braces { format!("{}()", s.name) } else { s.name }, replace)).collect();
    if !member {
        let extra: Vec<Suggestion> = others.into_iter().filter(|o| !out.iter().any(|s| s.label.trim_end_matches("()") == o.label.trim_end_matches("()"))).collect();
        out.extend(extra);
    }
    let mut seen = std::collections::HashSet::new();
    out.retain(|s| seen.insert(s.label.clone()));
    out.truncate(12);
    out
}

/// Apakah `path` adalah `target` atau berada di dalamnya.
fn under(path: &Path, target: &Path) -> bool {
    path.starts_with(target) || matches!((path.canonicalize(), target.canonicalize()), (Ok(p), Ok(t)) if p.starts_with(&t))
}

#[derive(Clone, Copy)]
enum Icon { Files, Ai, Git, Debug, Settings }

fn icon_button(ui: &mut egui::Ui, icon: Icon, tip: &str, enabled: bool, selected: bool) -> bool {
    let sense = if enabled { egui::Sense::click() } else { egui::Sense::hover() };
    let (rect, res) = ui.allocate_exact_size(egui::vec2(44.0, 44.0), sense);
    let vis = ui.visuals();
    if selected || (enabled && res.hovered()) { ui.painter().rect_filled(rect, 10.0, vis.widgets.hovered.bg_fill); }
    let color = if enabled { vis.strong_text_color() } else { vis.weak_text_color().gamma_multiply(0.6) };
    let line = egui::Stroke::new(1.8_f32, color);
    let c = rect.center();
    let at = |x: f32, y: f32| c + egui::vec2(x, y);
    let pt = ui.painter();
    let seg = |a: (f32, f32), b: (f32, f32)| { pt.line_segment([at(a.0, a.1), at(b.0, b.1)], line); };
    let path = |v: &[(f32, f32)]| for w in v.windows(2) { seg(w[0], w[1]); };
    match icon {
        Icon::Settings => {
            pt.circle_stroke(at(0.0, 0.0), 7.0, line);
            pt.circle_stroke(at(0.0, 0.0), 2.5, line);
            for k in 0..8 {
                let (y, x) = (k as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
                seg((x * 7.0, y * 7.0), (x * 11.0, y * 11.0));
            }
        }
        Icon::Files => {
            path(&[(-4.0, -11.0), (5.0, -11.0), (10.0, -6.0), (10.0, 6.0), (-4.0, 6.0), (-4.0, -11.0)]);
            path(&[(-4.0, -6.0), (-10.0, -6.0), (-10.0, 11.0), (4.0, 11.0), (4.0, 6.0)]);
        }
        Icon::Ai => path(&[(0.0, -12.0), (3.0, -3.0), (12.0, 0.0), (3.0, 3.0), (0.0, 12.0), (-3.0, 3.0), (-12.0, 0.0), (-3.0, -3.0), (0.0, -12.0)]),
        Icon::Git => {
            for (x, y) in [(-6.0, -8.0), (-6.0, 8.0), (7.0, -4.0)] { pt.circle_stroke(at(x, y), 3.0, line); }
            seg((-6.0, -5.0), (-6.0, 5.0));
            path(&[(7.0, -1.0), (5.0, 3.0), (-6.0, 4.0)]);
        }
        Icon::Debug => {
            pt.circle_stroke(at(0.0, 2.0), 7.0, line);
            seg((0.0, -5.0), (0.0, 9.0));
            for y in [-3.0, 2.0, 7.0] { seg((-7.0, y), (-12.0, y)); seg((7.0, y), (12.0, y)); }
            seg((-3.0, -5.0), (-6.0, -11.0));
            seg((3.0, -5.0), (6.0, -11.0));
        }
    }
    res.on_hover_text(tip).clicked()
}

/// Label pendek dan warna ikon berdasarkan nama atau ekstensi file.
fn file_kind(name: &str) -> (&'static str, Color32) {
    let n = name.to_lowercase();
    let rgb = Color32::from_rgb;
    if n.starts_with(".env") || n.ends_with(".pem") || n == "id_rsa" { return ("KEY", rgb(224, 108, 117)); }
    if n.starts_with(".git") { return ("GIT", rgb(240, 80, 50)); }
    match n.rsplit('.').next().unwrap_or("") {
        "html" | "htm" => ("<>", rgb(227, 79, 38)), "css" => ("#", rgb(41, 101, 241)),
        "js" | "mjs" | "cjs" => ("JS", rgb(203, 170, 20)), "ts" => ("TS", rgb(49, 120, 198)),
        "tsx" | "jsx" => ("RX", rgb(30, 150, 180)), "json" => ("{}", rgb(180, 140, 40)),
        "php" => ("PHP", rgb(119, 123, 180)), "py" => ("PY", rgb(55, 118, 171)), "rs" => ("RS", rgb(183, 100, 60)),
        "go" => ("GO", rgb(0, 150, 180)), "java" => ("JV", rgb(200, 100, 40)), "c" | "h" => ("C", rgb(90, 110, 190)),
        "cpp" | "cc" | "cxx" | "hpp" => ("C++", rgb(0, 89, 156)), "sql" => ("SQL", rgb(200, 90, 130)),
        "md" => ("MD", rgb(80, 130, 160)), "toml" | "yml" | "yaml" | "ini" | "lock" => ("CFG", rgb(130, 130, 140)),
        "png" | "jpg" | "jpeg" | "gif" | "svg" | "ico" | "webp" => ("IMG", rgb(130, 90, 180)),
        _ => ("TXT", rgb(110, 120, 135)),
    }
}

fn folder_color(name: &str) -> Color32 {
    let rgb = Color32::from_rgb;
    match name.to_lowercase().as_str() {
        "src" | "app" | "crates" | "lib" => rgb(97, 175, 239),
        "assets" | "images" | "img" | "public" | "static" => rgb(198, 120, 221),
        "test" | "tests" | "benches" => rgb(152, 195, 121),
        "node_modules" | "nodemodules" | "vendor" | "target" | "dist" | "build" => rgb(110, 118, 130),
        ".git" | ".github" => rgb(240, 80, 50),
        "config" | "settings" | "themes" => rgb(86, 182, 194),
        _ => rgb(220, 180, 100),
    }
}

const ICON_SIZE: egui::Vec2 = egui::vec2(16.0, 12.0);

fn file_icon(ui: &mut egui::Ui, name: &str) {
    let (label, color) = file_kind(name);
    let (r, _) = ui.allocate_exact_size(ICON_SIZE, egui::Sense::hover());
    ui.painter().rect_filled(r, 2.5, color);
    ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, label, FontId::monospace(7.0), Color32::WHITE);
}

fn folder_icon(ui: &mut egui::Ui, name: &str, open: bool) {
    let color = folder_color(name);
    let (r, _) = ui.allocate_exact_size(ICON_SIZE, egui::Sense::hover());
    let tab = egui::Rect::from_min_size(r.min + egui::vec2(1.0, 0.0), egui::vec2(6.0, 4.0));
    let body = egui::Rect::from_min_max(r.min + egui::vec2(1.0, 2.0), r.max - egui::vec2(1.0, 0.0));
    ui.painter().rect_filled(tab, 1.0, color);
    ui.painter().rect_filled(body, 2.0, if open { color.gamma_multiply(0.6) } else { color });
    if open { ui.painter().rect_filled(body.with_min_y(body.top() + 3.0), 2.0, color); }
}

/// Tombol kecil "+file" / "+folder" di kepala Explorer.
fn new_button(ui: &mut egui::Ui, folder: bool) -> egui::Response {
    let (r, res) = ui.allocate_exact_size(egui::vec2(22.0, 22.0), egui::Sense::click());
    if res.hovered() && ui.is_enabled() { ui.painter().rect_filled(r, 5.0, ui.visuals().widgets.hovered.bg_fill); }
    let color = if ui.is_enabled() { ui.visuals().text_color() } else { ui.visuals().weak_text_color() };
    let line = egui::Stroke::new(1.3_f32, color);
    let c = r.center();
    let path = |v: &[(f32, f32)]| for w in v.windows(2) {
        ui.painter().line_segment([c + egui::vec2(w[0].0, w[0].1), c + egui::vec2(w[1].0, w[1].1)], line);
    };
    if folder {
        path(&[(0.0, 5.0), (-8.0, 5.0), (-8.0, -6.0), (-3.0, -6.0), (-1.0, -4.0), (7.0, -4.0), (7.0, 0.0)]);
    } else {
        path(&[(-1.0, 7.0), (-6.0, 7.0), (-6.0, -7.0), (2.0, -7.0), (5.0, -4.0), (5.0, 0.0)]);
    }
    path(&[(2.0, 4.0), (8.0, 4.0)]);
    path(&[(5.0, 1.0), (5.0, 7.0)]);
    res.on_hover_text(if folder { "Folder baru" } else { "File baru" })
}

#[derive(Default)]
struct Completion { items: Vec<Suggestion>, selected: usize, at: usize, pos: egui::Pos2, pick: bool }

#[derive(Clone, Copy)]
struct Palette { bg: Color32, fg: Color32, side: Color32, comment: Color32, keyword: Color32, string: Color32, number: Color32, func: Color32, tag: Color32, attr: Color32, prop: Color32, ty: Color32, dark: bool }

fn palette(i: usize) -> Palette {
    let v: serde_json::Value = serde_json::from_str(THEMES[i]).unwrap_or_default();
    let c = |g: &str, k: &str| v[g][k].as_str().and_then(|s| Color32::from_hex(s).ok()).unwrap_or(Color32::GRAY);
    Palette {
        bg: c("colors", "editor.background"), fg: c("colors", "editor.foreground"), side: c("colors", "sidebar.background"),
        comment: c("syntax", "comment"), keyword: c("syntax", "keyword"), string: c("syntax", "string"),
        number: c("syntax", "number"), func: c("syntax", "function"),
        tag: c("syntax", "html_tag"), attr: c("syntax", "html_attr"), prop: c("syntax", "css_property"), ty: c("syntax", "type"), dark: v["variant"].as_str() != Some("light"),
    }
}

/// Lexer bahasa pemrograman (selain HTML/CSS).
fn code(text: &str, lang: &str, out: &mut Spans) {
    static WORDS: std::sync::OnceLock<std::collections::HashSet<&str>> = std::sync::OnceLock::new();
    let reserved = WORDS.get_or_init(|| KEYWORDS.split_whitespace().collect());
    let line_comment = match lang { "python" => "#", "sql" => "--", "json" => "\0", _ => "//" };
    let mut rest = text;
    while let Some(ch) = rest.chars().next() {
        let (len, kind) = if rest.starts_with(line_comment) {
            (rest.find('\n').unwrap_or(rest.len()), Kind::Comment)
        } else if rest.starts_with("/*") || rest.starts_with("<!--") {
            let end = if ch == '/' { "*/" } else { "-->" };
            (rest.find(end).map_or(rest.len(), |i| i + end.len()), Kind::Comment)
        } else if ch == '"' || ch == '\'' || ch == '`' {
            let mut esc = false;
            let end = rest.char_indices().skip(1).find(|&(_, c)| {
                let stop = (c == ch && !esc) || c == '\n';
                esc = c == '\\' && !esc;
                stop
            });
            (end.map_or(rest.len(), |(i, c)| i + c.len_utf8()), Kind::Str)
        } else if ch.is_alphanumeric() || ch == '_' {
            let n = rest.find(|c: char| !(c.is_alphanumeric() || c == '_')).unwrap_or(rest.len());
            let kind = if ch.is_ascii_digit() { Kind::Number }
                else if reserved.contains(&rest[..n]) { Kind::Keyword }
                else if rest[n..].starts_with('(') { Kind::Func }
                else { Kind::Plain };
            (n, kind)
        } else {
            (ch.len_utf8(), Kind::Plain)
        };
        web::push(out, len, kind);
        rest = &rest[len..];
    }
}

fn spans(text: &str, lang: &str) -> Spans {
    let mut out = Spans::new();
    match lang {
        "html" => web::html(text, &|script, o| code(script, "js", o), &mut out),
        "css" => web::css(text, false, &mut out),
        _ => code(text, lang, &mut out),
    }
    out
}

fn highlight(text: &str, lang: &str, p: Palette, font: &FontId) -> LayoutJob {
    let mut job = LayoutJob::default();
    let mut push = |s: &str, c: Color32| job.append(s, 0.0, TextFormat::simple(font.clone(), c));
    if text.len() > MAX_HIGHLIGHT { push(text, p.fg); return job; }
    let mut at = 0;
    for (len, kind) in spans(text, lang) {
        let color = match kind {
            Kind::Plain => p.fg, Kind::Comment => p.comment, Kind::Keyword => p.keyword, Kind::Str => p.string,
            Kind::Number => p.number, Kind::Func => p.func, Kind::Tag => p.tag, Kind::Attr => p.attr,
            Kind::Prop => p.prop, Kind::Type => p.ty,
        };
        push(&text[at..at + len], color);
        at += len;
    }
    job
}

struct Doc { id: u64, lang_override: Option<&'static str>, path: Option<PathBuf>, text: String, dirty: Option<Instant> }

impl Doc {
    fn name(&self) -> String {
        self.path.as_ref().and_then(|p| p.file_name()).map_or("Untitled".into(), |n| n.to_string_lossy().into_owned())
    }
    fn lang(&self) -> (&'static str, &'static str) {
        let manual = self.lang_override.and_then(|id| patra_syntax::LOCKED_LANGUAGES.iter().find(|l| l.id == id));
        let detected = self.path.as_ref().and_then(|p| p.extension()).and_then(|e| e.to_str())
            .and_then(patra_syntax::detect_language_by_ext);
        manual.or(detected).map_or(("", "Plain Text"), |l| (l.id, l.display_name))
    }
    /// Tulis ke file sementara lalu rename, agar file asli tidak rusak bila gagal.
    fn save(&mut self) -> std::io::Result<()> {
        if self.path.is_none() { self.path = rfd::FileDialog::new().save_file(); }
        if let Some(path) = &self.path {
            let mut tmp = path.clone().into_os_string();
            tmp.push(".patra-tmp");
            std::fs::write(&tmp, &self.text)?;
            std::fs::rename(&tmp, path)?;
            self.dirty = None;
        }
        Ok(())
    }
}

/// Salinan pemulihan untuk perubahan yang belum tersimpan.
fn recovery_dir() -> PathBuf {
    std::env::var_os("APPDATA").map_or_else(std::env::temp_dir, PathBuf::from).join("Patra").join("recovery")
}
fn backup_path(id: u64) -> PathBuf { recovery_dir().join(format!("{}-{id}.bak", std::process::id())) }

#[derive(Default)]
struct App { docs: Vec<Doc>, active: usize, root: Option<PathBuf>, theme: usize, sidebar: bool, cursor: (usize, usize), message: String, next_id: u64, comp: Completion, closing: Option<u64>, quitting: bool, hide_minimap: bool, autosave: usize, trusted: bool, lsp: std::collections::HashMap<&'static str, Option<Lsp>>, last_active: u64, scroll: (f32, f32, f32), jump: Option<f32>, settings: PatraSettings, settings_open: bool, ai_view: bool, chat: Chat, selected_dir: Option<PathBuf>, creating: Option<NewEntry>, focus_editor: bool, js: jsdeps::Index, last_tab: (u64, u32) }

struct NewEntry { dir: PathBuf, folder: bool, name: String, focus: bool }

impl App {
    fn add(&mut self, path: Option<PathBuf>, text: String) {
        self.next_id += 1;
        self.docs.push(Doc { id: self.next_id, lang_override: None, path, text, dirty: None });
        self.active = self.docs.len() - 1;
        self.comp = Completion::default();
    }
    fn recover(&mut self) {
        let Ok(entries) = std::fs::read_dir(recovery_dir()) else { return };
        for path in entries.flatten().map(|e| e.path()) {
            let Ok(text) = std::fs::read_to_string(&path) else { continue };
            // Dibuka sebagai tab baru agar file di disk tidak tertimpa tanpa persetujuan.
            self.add(None, text.clone());
            if let Some(d) = self.docs.last_mut() {
                d.dirty = Some(Instant::now());
                if std::fs::write(backup_path(d.id), &text).is_ok() { let _ = std::fs::remove_file(path); }
            }
            self.message = "Perubahan yang belum tersimpan berhasil dipulihkan".into();
        }
    }
    fn remove(&mut self, i: usize) {
        let _ = std::fs::remove_file(backup_path(self.docs[i].id));
        self.docs.remove(i);
        if self.active > i { self.active -= 1; }
        self.active = self.active.min(self.docs.len().saturating_sub(1));
        self.comp = Completion::default();
    }
    /// Samakan tab yang tidak punya perubahan dengan isi disk setelah AI Agent bekerja.
    fn sync_from_disk(&mut self) {
        for i in (0..self.docs.len()).rev() {
            let Some(path) = self.docs[i].path.clone().filter(|_| self.docs[i].dirty.is_none()) else { continue };
            match std::fs::read_to_string(&path) {
                Ok(text) => self.docs[i].text = text,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => self.remove(i),
                Err(_) => {}
            }
        }
        self.comp = Completion::default();
    }
    fn open(&mut self, path: &Path) {
        if let Some(i) = self.docs.iter().position(|d| d.path.as_deref() == Some(path)) { self.active = i; return; }
        let result = std::fs::metadata(path).map_err(|e| e.to_string()).and_then(|m| {
            if m.len() > MAX_OPEN { return Err("file di atas 5 MB belum didukung".into()); }
            std::fs::read_to_string(path).map_err(|e| format!("bukan teks UTF-8 atau tidak terbaca: {e}"))
        });
        match result {
            Ok(text) => {
                self.message = if text.contains('\u{202E}') { "PERINGATAN: file berisi karakter U+202E".into() } else { String::new() };
                self.add(Some(path.to_path_buf()), text);
            }
            Err(e) => self.message = e,
        }
    }
    fn save(&mut self, i: usize) -> bool {
        match self.docs.get_mut(i).map(Doc::save) {
            Some(Err(e)) => { self.message = format!("Gagal menyimpan: {e}"); false }
            _ => self.docs.get(i).is_none_or(|d| d.dirty.is_none()),
        }
    }
    fn start_create(&mut self, ctx: &egui::Context, folder: bool) {
        let Some(root) = self.root.clone() else { return };
        let dir = self.selected_dir.clone().filter(|d| d.starts_with(&root) && d.is_dir()).unwrap_or_else(|| root.clone());
        // Buka seluruh folder induk agar kotak nama terlihat.
        for d in dir.ancestors().take_while(|d| *d != root) { ctx.data_mut(|m| m.insert_temp(egui::Id::new(("folder", d)), true)); }
        self.creating = Some(NewEntry { dir, folder, name: String::new(), focus: true });
    }
    fn name_input(&mut self, ui: &mut egui::Ui) {
        let Some(new) = self.creating.as_mut() else { return };
        let (mut lost, mut enter) = (false, false);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.add_space(16.0);
            if new.folder { folder_icon(ui, &new.name, false); } else { file_icon(ui, &new.name); }
            let hint = if new.folder { "nama folder" } else { "nama file" };
            let res = ui.add(egui::TextEdit::singleline(&mut new.name).hint_text(hint).desired_width(160.0));
            if std::mem::take(&mut new.focus) { res.request_focus(); res.scroll_to_me(None); }
            lost = res.lost_focus();
            enter = lost && ui.input(|i| i.key_pressed(Key::Enter));
        });
        // Enter ini milik kotak nama; jangan diteruskan ke editor.
        if enter { ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter)); }
        if enter && !new.name.trim().is_empty() {
            match explorer::create_entry(&new.dir, &new.name, new.folder) {
                Ok(path) => {
                    let folder = new.folder;
                    self.creating = None;
                    self.message.clear();
                    if folder { self.selected_dir = Some(path); } else { self.open(&path); self.focus_editor = true; }
                }
                Err(e) => { self.message = e; new.focus = true; ui.ctx().request_repaint(); }
            }
        } else if lost {
            self.creating = None;
        }
    }
    fn explorer(&mut self, ui: &mut egui::Ui) {
        let root = self.root.clone();
        ui.horizontal(|ui| {
            let name = root.as_deref().and_then(Path::file_name).map_or_else(|| "Explorer".to_string(), |n| n.to_string_lossy().into_owned());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let (mut folder, mut file) = (false, false);
                ui.add_enabled_ui(root.is_some(), |ui| {
                    folder = new_button(ui, true).clicked();
                    file = new_button(ui, false).clicked();
                });
                if folder || file { self.start_create(ui.ctx(), folder); }
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    if ui.add(egui::Label::new(RichText::new(name).strong()).truncate().sense(egui::Sense::click())).clicked() { self.selected_dir = None; }
                });
            });
        });
        egui::ScrollArea::both().auto_shrink(false).show(ui, |ui| {
            // Baris pohon berkas dirapatkan.
            ui.spacing_mut().item_spacing.y = 1.0;
            ui.spacing_mut().interact_size.y = 20.0;
            ui.spacing_mut().button_padding = egui::vec2(6.0, 1.0);
            match root {
                Some(root) => self.tree(ui, &root),
                None => { ui.label("File > Buka Folder"); }
            }
        });
    }
    fn settings_window(&mut self, ctx: &egui::Context) {
        let mut open = self.settings_open;
        let mut changed = false;
        egui::Window::new("Pengaturan").open(&mut open).collapsible(false).resizable(false)
            .anchor(egui::Align2::LEFT_BOTTOM, [76.0, -48.0]).show(ctx, |ui| {
                ui.strong("Jenis font");
                for name in config::FONTS {
                    let sample = RichText::new(name).family(egui::FontFamily::Name(name.into()));
                    changed |= ui.radio_value(&mut self.settings.font_family, name.to_string(), sample).changed();
                }
                ui.add_space(6.0);
                ui.strong("Ukuran font");
                let res = ui.add(egui::Slider::new(&mut self.settings.font_size, config::FONT_SIZES).step_by(1.0).suffix(" px"));
                changed |= res.drag_stopped() || (res.changed() && !res.dragged());
            });
        self.settings_open = open;
        if changed && let Err(e) = config::save(&self.settings) { self.message = format!("Gagal menyimpan pengaturan: {e}"); }
    }
    fn tree(&mut self, ui: &mut egui::Ui, dir: &Path) {
        if self.creating.as_ref().is_some_and(|n| n.dir == dir) { self.name_input(ui); }
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        let mut items: Vec<(bool, PathBuf)> = entries.flatten().map(|e| (!e.path().is_dir(), e.path())).collect();
        items.sort();
        for (is_file, path) in items {
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            if !is_file {
                let id = egui::Id::new(("folder", &path));
                let mut open = ui.data(|d| d.get_temp::<bool>(id)).unwrap_or(false);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    ui.label(if open { "⏷" } else { "⏵" });
                    folder_icon(ui, &name, open);
                    let selected = self.selected_dir.as_ref() == Some(&path);
                    if ui.selectable_label(selected, &name).clicked() { open = !open; self.selected_dir = Some(path.clone()); }
                });
                ui.data_mut(|d| d.insert_temp(id, open));
                if open { ui.indent(id, |ui| self.tree(ui, &path)); }
            } else {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    ui.add_space(16.0);
                    file_icon(ui, &name);
                    let active = self.docs.get(self.active).is_some_and(|d| d.path.as_ref() == Some(&path));
                    let label = if patra_security::is_secret_path(&path) { format!("{name}  [rahasia]") } else { name.clone() };
                    if ui.selectable_label(active, label).clicked() { self.selected_dir = path.parent().map(Path::to_path_buf); self.open(&path); }
                });
            }
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        let p = palette(self.theme);
        let font = config::font(&self.settings);
        self.chat.poll();
        let docs = &self.docs;
        self.chat.agent.poll(self.root.as_deref(), &|target| docs.iter().any(|d| d.dirty.is_some() && d.path.as_deref().is_some_and(|p| under(p, target))));
        if self.chat.agent.take_changed() { self.sync_from_disk(); }
        if self.chat.agent.waiting() && !(self.sidebar && self.ai_view) { self.message = "AI Agent menunggu persetujuan (buka panel AI)".into(); }
        let mut v = if p.dark { egui::Visuals::dark() } else { egui::Visuals::light() };
        v.panel_fill = p.side;
        v.extreme_bg_color = p.bg;
        let round = egui::Rounding::same(8.0);
        for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] { w.rounding = round; }
        v.window_rounding = round;
        v.menu_rounding = round;
        ctx.set_visuals(v);
        ctx.style_mut(|s| {
            s.spacing.item_spacing = egui::vec2(10.0, 8.0);
            s.spacing.button_padding = egui::vec2(12.0, 6.0);
            s.spacing.interact_size.y = 28.0;
        });
        let bar = egui::Frame::none().fill(p.side).inner_margin(egui::Margin::symmetric(12.0, 8.0));
        let key = |k| ctx.input_mut(|i| i.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, k)));
        let (mut new, mut file, mut folder, mut save) = (key(Key::N), key(Key::O), false, key(Key::S));

        egui::TopBottomPanel::top("menu").frame(bar).show(ctx, |ui| egui::menu::bar(ui, |ui| {
            ui.menu_button("File", |ui| {
                new |= ui.button("Baru  Ctrl+N").clicked();
                file |= ui.button("Buka File  Ctrl+O").clicked();
                folder = ui.button("Buka Folder").clicked();
                save |= ui.button("Simpan  Ctrl+S").clicked();
                if new || file || folder || save { ui.close_menu(); }
            });
            ui.menu_button("View", |ui| {
                ui.checkbox(&mut self.sidebar, "Explorer");
                let mut map = !self.hide_minimap;
                if ui.checkbox(&mut map, "Minimap").changed() { self.hide_minimap = !map; }
                for (i, n) in ["One Dark Pro", "One Light Pro", "One Dark Pro Dimmed"].iter().enumerate() {
                    ui.radio_value(&mut self.theme, i, *n);
                }
            });
            ui.menu_button("Auto Save", |ui| {
                for (i, n) in ["Setelah 500 ms", "Saat pindah tab / jendela", "Mati"].iter().enumerate() { ui.radio_value(&mut self.autosave, i, *n); }
            });
            ui.menu_button("LSP", |ui| {
                if ui.checkbox(&mut self.trusted, "Percayai folder ini & aktifkan LSP").changed() { self.lsp.clear(); }
            });
            ui.add_enabled(false, egui::Button::new("Terminal"));
        }));
        if new { self.add(None, String::new()); }
        if file { if let Some(f) = rfd::FileDialog::new().pick_file() { self.open(&f); } }
        if folder { if let Some(f) = rfd::FileDialog::new().pick_folder() { self.root = Some(f); self.sidebar = true; self.ai_view = false; self.selected_dir = None; self.creating = None; } }
        if save { self.save(self.active); }

        egui::TopBottomPanel::bottom("status").frame(bar).show(ctx, |ui| ui.horizontal(|ui| {
            ui.label(format!("Ln {}, Col {}", self.cursor.0, self.cursor.1));
            ui.add_space(12.0);
            ui.label("UTF-8");
            ui.add_space(12.0);
            if let Some(d) = self.docs.get_mut(self.active) {
                let before = d.lang_override;
                egui::ComboBox::from_id_salt("bahasa").selected_text(d.lang().1).height(420.0).show_ui(ui, |ui| {
                    ui.selectable_value(&mut d.lang_override, None, "Otomatis (dari ekstensi)");
                    let mut languages: Vec<_> = patra_syntax::LOCKED_LANGUAGES.iter().collect();
                    languages.sort_by_key(|l| l.display_name.to_lowercase());
                    for l in languages { ui.selectable_value(&mut d.lang_override, Some(l.id), l.display_name); }
                });
                if before != d.lang_override { self.comp = Completion::default(); }
            }
            ui.add_space(12.0);
            if let Some(d) = self.docs.get(self.active) { ui.label(if d.dirty.is_some() { "Belum tersimpan" } else if d.path.is_some() { "Tersimpan" } else { "" }); }
            ui.label(RichText::new(&self.message).color(p.number));
        }));
        egui::SidePanel::left("activity").frame(bar).exact_width(68.0).resizable(false).show(ctx, |ui| {
            if icon_button(ui, Icon::Files, "Explorer", true, self.sidebar && !self.ai_view) {
                self.sidebar = self.ai_view || !self.sidebar;
                self.ai_view = false;
            }
            if icon_button(ui, Icon::Ai, "AI Chat", true, self.sidebar && self.ai_view) {
                self.sidebar = !self.ai_view || !self.sidebar;
                self.ai_view = true;
            }
            if icon_button(ui, Icon::Git, "Git (fitur belum tersedia)", true, false) { self.message = "Fitur Git belum tersedia".into(); }
            if icon_button(ui, Icon::Debug, "Debug (fitur belum tersedia)", true, false) { self.message = "Fitur Debug belum tersedia".into(); }
            ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                if icon_button(ui, Icon::Settings, "Pengaturan", true, self.settings_open) { self.settings_open = !self.settings_open; }
            });
        });
        if self.sidebar && self.ai_view {
            egui::SidePanel::left("ai").frame(bar).default_width(300.0).width_range(240.0..=520.0).show(ctx, |ui| {
                let file = self.docs.get(self.active).map(|d| OpenFile { name: d.name(), path: d.path.as_deref(), text: &d.text });
                // Panel chat sempit: ukuran kode tidak mengikuti font editor yang besar.
                let body = egui::TextStyle::Body.resolve(ui.style()).size;
                let code_font = FontId::new(font.size.min(body), font.family.clone());
                let style = CodeStyle { background: p.bg, highlight: &move |code, lang| highlight(code, lang, p, &code_font) };
                if let Some(e) = self.chat.show(ui, &mut self.settings, file, &style) { self.message = e; }
            });
        } else if self.sidebar {
            egui::SidePanel::left("explorer").frame(bar).default_width(250.0).show(ctx, |ui| self.explorer(ui));
        }
        self.settings_window(ctx);

        if let Some(doc) = self.docs.get(self.active).filter(|_| !self.hide_minimap) {
            egui::SidePanel::right("minimap").exact_width(110.0).resizable(false)
                .frame(egui::Frame::none().fill(p.bg).inner_margin(8.0)).show(ctx, |ui| {
                    let (rect, res) = ui.allocate_exact_size(egui::vec2(ui.available_width(), ui.available_height() / 4.0), egui::Sense::click_and_drag());
                    let total = doc.text.split('\n').count();
                    let row = (rect.height() / total as f32).min(3.0);
                    // File panjang: lewati baris agar gambar tetap ringan.
                    let step = (1.0 / row).ceil().max(1.0) as usize;
                    for (n, line) in doc.text.split('\n').enumerate().step_by(step) {
                        let text = line.trim_start();
                        if text.is_empty() { continue; }
                        let indent = (line.len() - text.len()).min(40) as f32;
                        let color = if text.starts_with("//") || text.starts_with('#') { p.comment }
                            else if ["fn ", "def ", "function ", "class "].iter().any(|k| text.contains(k)) { p.func }
                            else { p.fg.gamma_multiply(0.5) };
                        let min = rect.min + egui::vec2(indent, n as f32 * row);
                        let width = (text.len() as f32).min(rect.width() - indent);
                        ui.painter().rect_filled(egui::Rect::from_min_size(min, egui::vec2(width, (row * 0.7).max(1.0))), 0.0, color);
                    }
                    let (offset, view, content) = self.scroll;
                    let map_h = total as f32 * row;
                    if content > 0.0 {
                        let top = rect.top() + offset / content * map_h;
                        let size = egui::vec2(rect.width(), (view / content).min(1.0) * map_h);
                        ui.painter().rect_filled(egui::Rect::from_min_size(egui::pos2(rect.left(), top), size), 4.0, p.fg.gamma_multiply(0.12));
                        if let Some(pos) = res.interact_pointer_pos() {
                            self.jump = Some(((pos.y - rect.top()) / map_h * content - view / 2.0).max(0.0));
                            ctx.request_repaint();
                        }
                    }
                });
        }

        egui::CentralPanel::default().frame(egui::Frame::none().fill(p.bg).inner_margin(16.0)).show(ctx, |ui| {
            let mut close = None;
            // Satu baris tab yang bisa digulir (roda mouse) dan selalu memperlihatkan tab aktif.
            let strip = egui::Rect::from_min_size(ui.cursor().min, egui::vec2(ui.available_width(), 40.0));
            if ui.rect_contains_pointer(strip) { ui.input_mut(|i| { i.smooth_scroll_delta.x += i.smooth_scroll_delta.y; i.smooth_scroll_delta.y = 0.0; }); }
            let current_tab = self.docs.get(self.active).map_or(0, |d| d.id);
            let current = (current_tab, ui.available_width() as u32);
            let reveal = std::mem::replace(&mut self.last_tab, current) != current;
            egui::ScrollArea::horizontal().id_salt("tabs").auto_shrink([false, true]).show(ui, |ui| ui.horizontal(|ui| {
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                ui.spacing_mut().item_spacing.x = 6.0;
                for (i, d) in self.docs.iter().enumerate() {
                    let mark = if d.dirty.is_some() { "  ●" } else { "" };
                    let tab = egui::Frame::none().fill(if i == self.active { p.side } else { p.bg }).rounding(8.0).inner_margin(4.0).show(ui, |ui| {
                        file_icon(ui, &d.name());
                        if ui.selectable_label(i == self.active, format!("{}{mark}", d.name())).clicked() { self.active = i; self.comp = Completion::default(); }
                        if ui.add(egui::Button::new("×").frame(false)).clicked() { close = Some(i); }
                    });
                    if reveal && i == self.active { tab.response.scroll_to_me(None); }
                }
            }));
            if let Some(i) = close {
                // File bernama disimpan langsung; sisanya tanya pengguna.
                if self.docs[i].dirty.is_none() || (self.autosave != 2 && self.docs[i].path.is_some() && self.save(i)) { self.remove(i); }
                else { self.closing = Some(self.docs[i].id); }
            }
            ui.add_space(8.0);
            // Dokumen HTML/CSS lain yang terbuka ikut menyumbang nama kelas dan variabel.
            let styles: Vec<String> = match self.docs.get(self.active).map(|d| d.lang().0) {
                Some("html" | "css") if ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Text(_) | egui::Event::Key { pressed: true, .. } | egui::Event::Paste(_)))) => self.docs.iter().enumerate()
                    .filter(|(i, d)| *i != self.active && matches!(d.lang().0, "html" | "css") && d.text.len() <= MAX_HIGHLIGHT)
                    .map(|(_, d)| d.text.clone()).collect(),
                _ => Vec::new(),
            };
            let Some(doc) = self.docs.get_mut(self.active) else { ui.label("Buka file atau tekan Ctrl+N"); return; };
            let lang = doc.lang().0;
            let id = egui::Id::new(("editor", doc.id));
            let comp = &mut self.comp;
            if std::mem::take(&mut self.focus_editor) { ctx.memory_mut(|m| m.request_focus(id)); }
            // Popup saran hanya berlaku untuk editor; jangan curi tombol dari input lain.
            let focused = ctx.memory(|m| m.focused());
            let ours = focused.is_none_or(|f| f == id);
            if !ours { comp.items.clear(); }
            let mut force = ours && ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::Space));
            if ours && !comp.items.is_empty() {
                ctx.input_mut(|i| {
                    let n = comp.items.len();
                    if n > 1 && i.consume_key(Modifiers::NONE, Key::ArrowDown) { comp.selected = (comp.selected + 1) % n; }
                    if n > 1 && i.consume_key(Modifiers::NONE, Key::ArrowUp) { comp.selected = (comp.selected + n - 1) % n; }
                    let enter = comp.items.get(comp.selected).is_some_and(|s| s.enter);
                    comp.pick |= i.consume_key(Modifiers::NONE, Key::Tab) || (enter && i.consume_key(Modifiers::NONE, Key::Enter));
                });
                if ctx.input(|i| i.key_pressed(Key::Escape)) { comp.items.clear(); ctx.memory_mut(|m| m.request_focus(id)); }
            }
            if std::mem::take(&mut comp.pick) {
                if let Some(chosen) = comp.items.get(comp.selected) {
                    let start = comp.at.saturating_sub(chosen.replace);
                    let range = byte_at(&doc.text, start)..byte_at(&doc.text, comp.at);
                    let has_paren = chosen.insert.ends_with("()") && doc.text[range.end..].starts_with('(');
                    let (insert, back) = if has_paren { (chosen.insert.trim_end_matches("()"), 0) } else { (chosen.insert.as_str(), chosen.back) };
                    doc.text.replace_range(range, insert);
                    doc.dirty = Some(Instant::now());
                    let mut state = egui::widgets::text_edit::TextEditState::load(ctx, id).unwrap_or_default();
                    let end = egui::text::CCursor::new((start + insert.chars().count()).saturating_sub(back));
                    state.cursor.set_char_range(Some(egui::text::CCursorRange::one(end)));
                    state.store(ctx, id);
                    ctx.memory_mut(|m| m.request_focus(id));
                }
                comp.items.clear();
                force = false;
            }
            let mut edited = false;
            if ctx.memory(|m| m.has_focus(id)) && let Some(mut state) = egui::widgets::text_edit::TextEditState::load(ctx, id)
                && let Some(range) = state.cursor.char_range() {
                let (from, to) = (range.primary.index.min(range.secondary.index), range.primary.index.max(range.secondary.index));
                let selection = ctx.input_mut(|i| {
                    if i.consume_key(Modifiers::ALT | Modifiers::SHIFT, Key::F) {
                        match typing::reindent(&doc.text, lang) {
                            Ok(tidy) => {
                                // Pertahankan kursor di baris yang sama.
                                let line = doc.text.chars().take(from).filter(|c| *c == '\n').count();
                                let end = tidy.split('\n').take(line + 1).map(|l| l.chars().count() + 1).sum::<usize>().saturating_sub(1);
                                edited = tidy != doc.text;
                                doc.text = tidy;
                                return Some((end, end));
                            }
                            Err(e) => self.message = e.into(),
                        }
                    }
                    // Hanya ketikan pertama di frame ini, agar urutan karakter tetap benar.
                    let (at, key) = i.events.iter().enumerate().find_map(|(n, e)| match e {
                        egui::Event::Text(t) => Some((n, t.chars().next().filter(|_| t.chars().count() == 1).map(Typed::Char))),
                        egui::Event::Key { key, pressed: true, modifiers, .. } if modifiers.is_none() => match key {
                            Key::Enter => Some((n, Some(Typed::Enter))),
                            Key::Tab => Some((n, Some(Typed::Tab))),
                            Key::Backspace => Some((n, Some(Typed::Backspace))),
                            _ => None,
                        },
                        egui::Event::Paste(_) | egui::Event::Cut => Some((n, None)),
                        _ => None,
                    })?;
                    let new = typing::apply(&mut doc.text, from, to, key?, lang)?;
                    i.events.remove(at);
                    edited = true;
                    Some(new)
                });
                if let Some((a, b)) = selection {
                    state.cursor.set_char_range(Some(egui::text::CCursorRange::two(egui::text::CCursor::new(a), egui::text::CCursor::new(b))));
                    state.store(ctx, id);
                }
            }
            let mut area = egui::ScrollArea::both().id_salt(doc.id).auto_shrink(false);
            if let Some(y) = self.jump.take() { area = area.vertical_scroll_offset(y); }
            let scrolled = area.show(ui, |ui| ui.horizontal_top(|ui| {
                let lines = doc.text.split('\n').count();
                let numbers: Vec<String> = (1..=lines).map(|n| format!("{n:>4}")).collect();
                ui.vertical(|ui| {
                    ui.add_space(2.0);
                    ui.add(egui::Label::new(RichText::new(numbers.join("\n")).font(font.clone()).color(p.comment)).extend());
                });
                let mut layouter = |ui: &egui::Ui, s: &str, _: f32| ui.fonts(|f| f.layout_job(highlight(s, lang, p, &font)));
                let before_len = doc.text.len();
                let out = egui::TextEdit::multiline(&mut doc.text).id(id).code_editor().font(font.clone()).frame(false)
                    .desired_width(f32::INFINITY).desired_rows(30).layouter(&mut layouter).show(ui);
                let changed = out.response.changed() || edited;
                if changed { doc.dirty = (doc.path.is_some() || !doc.text.is_empty()).then(Instant::now); }
                if let Some(c) = out.cursor_range {
                    self.cursor = (c.primary.rcursor.row + 1, c.primary.rcursor.column + 1);
                    let at = c.primary.ccursor.index;
                    // Satu karakter `>` baru diketik: tutup tag secara otomatis.
                    if changed && lang == "html" && doc.text.len() == before_len + 1 && doc.text.len() <= MAX_HIGHLIGHT
                        && let Some(tag) = web::auto_close(&doc.text, byte_at(&doc.text, at)) {
                        doc.text.insert_str(byte_at(&doc.text, at), &tag);
                        ctx.request_repaint();
                    }
                    if out.response.has_focus() {
                        if changed || force {
                            let pos = out.galley_pos + out.galley.pos_from_cursor(&c.primary).left_bottom().to_vec2();
                            let sources: Vec<&str> = std::iter::once(doc.text.as_str()).chain(styles.iter().map(String::as_str)).collect();
                            let mut items = completions(&doc.text, at, lang, force, &sources);
                            if matches!(lang, "js" | "ts" | "tsx") && doc.text.len() <= MAX_HIGHLIGHT {
                                let dir = doc.path.as_deref().and_then(Path::parent).map(Path::to_path_buf).or_else(|| self.root.clone());
                                items = js_completions(&mut self.js, dir.as_deref(), &doc.text, at, force, items);
                            }
                            *comp = Completion { items, selected: 0, at, pos, pick: false };
                            let head = &doc.text[..byte_at(&doc.text, at)];
                            let wanted = force || !prefix_at(&doc.text, at, lang).is_empty() || [".", "->", "::"].iter().any(|t| head.ends_with(t));
                            if let Some(Some(server)) = self.lsp.get_mut(lang) { server.latest = 0; }
                            if self.trusted && wanted && !lang.is_empty() {
                                let file = doc.path.clone().unwrap_or_else(|| {
                                    let ext = patra_syntax::LOCKED_LANGUAGES.iter().find(|l| l.id == lang).and_then(|l| l.extensions.first()).unwrap_or(&"txt");
                                    std::env::temp_dir().join(format!("patra-{}.{ext}", doc.id))
                                });
                                let root = self.root.clone().or_else(|| file.parent().map(Path::to_path_buf)).unwrap_or_default();
                                let wake = ctx.clone();
                                match self.lsp.entry(lang).or_insert_with(|| Lsp::start(lang, &root, move || wake.request_repaint())) {
                                    Some(server) => {
                                        let line = head.matches('\n').count();
                                        let col = head.rsplit('\n').next().unwrap_or("").encode_utf16().count();
                                        server.complete(&uri(&file), lang, &doc.text, line, col);
                                    }
                                    None => self.message = "Language server belum terpasang; memakai saran bawaan".into(),
                                }
                            }
                        } else if at != comp.at {
                            comp.items.clear();
                            if let Some(Some(server)) = self.lsp.get_mut(lang) { server.latest = 0; }
                        }
                    }
                }
            }));
            if doc.dirty.is_some_and(|t| t.elapsed() < Duration::from_millis(30)) {
                if let Err(e) = std::fs::create_dir_all(recovery_dir()).and_then(|()| std::fs::write(backup_path(doc.id), &doc.text)) {
                    self.message = format!("Cadangan pemulihan gagal: {e}");
                }
            }
            self.scroll = (scrolled.state.offset.y, scrolled.inner_rect.height(), scrolled.content_size.y);
        });

        if let Some(doc) = self.docs.get(self.active) {
            let lang = doc.lang().0;
            if let Some(Some(server)) = self.lsp.get_mut(lang) {
                let was_ready = server.ready;
                if let Some(mut items) = server.poll() {
                    let prefix = prefix_at(&doc.text, self.comp.at, lang).to_lowercase();
                    let sigil = doc.text[..byte_at(&doc.text, self.comp.at - prefix.chars().count())].ends_with('$');
                    items.retain(|i| i.text.trim_start_matches('$').to_lowercase().starts_with(&prefix));
                    items.sort_by(|a, b| a.sort.cmp(&b.sort));
                    if !items.is_empty() {
                        let replace = prefix.chars().count();
                        self.comp.items = items.into_iter().take(12)
                            .map(|i| item(if sigil { i.text.trim_start_matches('$').to_string() } else { i.text }, replace)).collect();
                        self.comp.selected = 0;
                    }
                }
                if !was_ready && server.ready { self.message = "LSP siap (Ctrl+Space untuk memunculkan saran)".into(); }
            }
        }

        if !self.comp.items.is_empty() && self.closing.is_none() {
            egui::Area::new(egui::Id::new("saran")).order(egui::Order::Foreground).fixed_pos(self.comp.pos).constrain(true).show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.set_width(220.0);
                    for (i, word) in self.comp.items.iter().enumerate() {
                        if ui.selectable_label(i == self.comp.selected, RichText::new(&word.label).font(font.clone())).clicked() {
                            self.comp.selected = i;
                            self.comp.pick = true;
                            ctx.request_repaint();
                        }
                    }
                });
            });
        }

        if let Some(i) = self.closing.and_then(|id| self.docs.iter().position(|d| d.id == id)) {
            let (mut keep, mut discard, mut cancel) = (false, false, false);
            egui::Window::new("Simpan perubahan?").collapsible(false).resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(ctx, |ui| {
                    ui.label(format!("\"{}\" belum disimpan.", self.docs[i].name()));
                    ui.horizontal(|ui| {
                        keep = ui.button("Simpan").clicked();
                        discard = ui.button("Jangan simpan").clicked();
                        cancel = ui.button("Batal").clicked();
                    });
                });
            if discard || (keep && self.save(i)) {
                self.remove(i);
                self.closing = None;
                if self.quitting { ctx.send_viewport_cmd(egui::ViewportCommand::Close); }
            }
            if cancel { self.closing = None; self.quitting = false; }
        }

        // Auto save (PRD 4.1): setelah jeda, saat fokus berpindah, atau mati.
        let current = self.docs.get(self.active).map_or(0, |d| d.id);
        let moved = current != self.last_active || ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::WindowFocused(false))));
        self.last_active = current;
        for i in 0..self.docs.len() {
            if let (true, Some(t)) = (self.docs[i].path.is_some(), self.docs[i].dirty) {
                let due = (self.autosave == 0 && t.elapsed() >= Duration::from_millis(500)) || (self.autosave == 1 && moved);
                if due { if !self.save(i) { self.docs[i].dirty = Some(Instant::now()); } }
                else if self.autosave == 0 { ctx.request_repaint_after(Duration::from_millis(100)); }
            }
            if self.docs[i].dirty.is_none() { let _ = std::fs::remove_file(backup_path(self.docs[i].id)); }
        }
        // Saat jendela ditutup, batalkan bila masih ada data yang belum tersimpan.
        if ctx.input(|i| i.viewport().close_requested()) {
            if self.autosave != 2 { for i in 0..self.docs.len() { if self.docs[i].path.is_some() && self.docs[i].dirty.is_some() { self.save(i); } } }
            if let Some((i, d)) = self.docs.iter().enumerate().find(|(_, d)| d.dirty.is_some()) {
                (self.active, self.closing, self.quitting) = (i, Some(d.id), true);
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                ctx.request_repaint();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Butuh `pylsp` di PATH: cargo test -- --ignored
    #[test]
    #[ignore]
    fn lsp_python() {
        let file = std::env::temp_dir().join("patra_t.py");
        let mut server = Lsp::start("python", &std::env::temp_dir(), || {}).expect("server");
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(60) {
            if let Some(items) = server.poll() { assert!(items.iter().any(|i| i.text.starts_with("getcwd"))); return; }
            if server.ready && server.latest == 0 { server.complete(&uri(&file), "python", "import os\nos.getc", 1, 7); }
            std::thread::sleep(Duration::from_millis(50));
        }
        panic!("tidak ada jawaban");
    }
    #[test]
    fn saran_keyword_dan_kata_dokumen() {
        let labels = |t: &str, n, l| suggest(t, n, l, false).into_iter().map(|s| s.label).collect::<Vec<_>>();
        assert!(labels("de", 2, "python").contains(&"def".to_string()));
        assert_eq!(labels("sort", 4, "php")[0], "sort()");
        assert!(labels("mysqli_q", 8, "php").contains(&"mysqli_query()".to_string()));
        assert_eq!(labels("nilaiTotal = 1\nnil", 18, ""), vec!["nilaiTotal"]);
        assert_eq!(prefix_at("é = pri", 7, "python"), "pri");
    }
}

pub fn run() -> eframe::Result {
    let mut app = App { sidebar: true, cursor: (1, 1), settings: config::load(), ..App::default() };
    app.recover();
    let mut options = eframe::NativeOptions::default();
    if let Ok(icon) = eframe::icon_data::from_png_bytes(include_bytes!("../../../assets/icons/patra-icon.png")) {
        options.viewport = options.viewport.with_icon(icon);
    }
    eframe::run_native("Patra", options, Box::new(|cc| {
        config::install_fonts(&cc.egui_ctx);
        Ok(Box::new(app))
    }))
}
