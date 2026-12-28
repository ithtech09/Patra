//! Syntax highlighting dan autocomplete HTML/CSS (termasuk <style>, <script>, dan style="").
//! Lexer satu lintasan (linear terhadap ukuran file) agar latency ketik tetap rendah.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind { Plain, Comment, Keyword, Str, Number, Func, Tag, Attr, Prop, Type }

/// Rentang berurutan `(panjang byte, jenis)` yang menutupi seluruh teks.
pub type Spans = Vec<(usize, Kind)>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Suggestion {
    pub label: String,
    pub insert: String,
    /// Jumlah karakter kursor mundur setelah disisipkan.
    pub back: usize,
    /// Jumlah karakter sebelum kursor yang diganti.
    pub replace: usize,
    /// `false`: hanya Tab yang menerima, Enter tetap membuat baris baru.
    pub enter: bool,
}

pub fn push(out: &mut Spans, len: usize, kind: Kind) {
    if len == 0 { return; }
    match out.last_mut() {
        Some(last) if last.1 == kind => last.0 += len,
        _ => out.push((len, kind)),
    }
}

fn run(s: &str, f: impl Fn(char) -> bool) -> usize { s.find(|c: char| !f(c)).unwrap_or(s.len()) }
fn name_char(c: char) -> bool { c.is_alphanumeric() || matches!(c, '-' | '_' | ':') }
fn ident_char(c: char) -> bool { c.is_alphanumeric() || matches!(c, '-' | '_') }
fn through(s: &str, end: &str, from: usize) -> usize { s[from..].find(end).map_or(s.len(), |i| from + i + end.len()) }
/// Panjang string berkutip; berhenti di akhir baris bila tidak ditutup.
fn quoted(s: &str) -> usize {
    let mut it = s.char_indices();
    let Some((_, q)) = it.next() else { return 0 };
    let mut esc = false;
    for (i, c) in it {
        if c == '\n' { return i; }
        if c == q && !esc { return i + 1; }
        esc = c == '\\' && !esc;
    }
    s.len()
}

/// Apakah segmen CSS yang dimulai di sini berupa selector (`{` muncul sebelum `;` atau `}`).
fn is_selector(s: &str) -> bool {
    let b = s.as_bytes();
    let (mut i, mut quote) = (0, 0u8);
    while i < b.len() {
        let c = b[i];
        if quote != 0 { if c == quote || c == b'\n' { quote = 0; } }
        else if c == b'"' || c == b'\'' { quote = c; }
        else if c == b'/' && b.get(i + 1) == Some(&b'*') { i = through(s, "*/", i + 2); continue; }
        else if c == b'{' { return true; }
        else if c == b';' || c == b'}' { return false; }
        i += 1;
    }
    false
}

pub fn css(text: &str, inline: bool, out: &mut Spans) {
    let (mut i, mut depth) = (0, usize::from(inline));
    let (mut selector, mut value, mut fresh) = (!inline, false, true);
    while i < text.len() {
        let rest = &text[i..];
        let Some(c) = rest.chars().next() else { break };
        if fresh && !c.is_whitespace() && !rest.starts_with("/*") {
            selector = !inline && (depth == 0 || is_selector(rest));
            fresh = false;
        }
        let next = rest[c.len_utf8()..].chars().next();
        let (len, kind) = if rest.starts_with("/*") {
            (through(rest, "*/", 2), Kind::Comment)
        } else if c == '"' || c == '\'' {
            (quoted(rest), Kind::Str)
        } else if matches!(c, '{' | '}' | ';') {
            if c == '{' { depth += 1; } else if c == '}' { depth = depth.saturating_sub(1); }
            value = false;
            fresh = true;
            (1, Kind::Plain)
        } else if c == '@' || c == '!' {
            (1 + run(&rest[1..], ident_char), Kind::Keyword)
        } else if selector {
            if c == '.' { (1 + run(&rest[1..], ident_char), Kind::Attr) }
            else if c == '#' { (1 + run(&rest[1..], ident_char), Kind::Func) }
            else if c == ':' {
                let colons = run(rest, |c| c == ':');
                (colons + run(&rest[colons..], ident_char), Kind::Keyword)
            } else if c.is_ascii_digit() { (run(rest, |c| c.is_ascii_alphanumeric() || c == '.' || c == '%'), Kind::Number) }
            else if ident_char(c) { (run(rest, ident_char), Kind::Tag) }
            else if c == '*' { (1, Kind::Tag) }
            else { (c.len_utf8(), Kind::Plain) }
        } else if c == ':' && !value {
            value = true;
            (1, Kind::Plain)
        } else if c.is_ascii_digit() || (matches!(c, '.' | '-' | '+') && next.is_some_and(|n| n.is_ascii_digit())) {
            (1 + run(&rest[1..], |c| c.is_ascii_alphanumeric() || c == '.' || c == '%'), Kind::Number)
        } else if c == '#' {
            (1 + run(&rest[1..], ident_char), Kind::Number)
        } else if ident_char(c) {
            let n = run(rest, ident_char);
            let kind = if rest.starts_with("--") { Kind::Tag }
                else if rest[n..].starts_with('(') { Kind::Func }
                else if value { Kind::Type }
                else { Kind::Prop };
            (n, kind)
        } else {
            (c.len_utf8(), Kind::Plain)
        };
        push(out, len, kind);
        i += len;
    }
}

/// Posisi `</name` tanpa membedakan huruf besar/kecil.
fn find_close(s: &str, name: &str) -> Option<usize> {
    s.match_indices("</").map(|(i, _)| i).find(|&i| s.get(i + 2..i + 2 + name.len()).is_some_and(|n| n.eq_ignore_ascii_case(name)))
}

/// `script` menyorot isi <script> (memakai lexer JavaScript milik editor).
pub fn html(text: &str, script: &dyn Fn(&str, &mut Spans), out: &mut Spans) {
    let mut i = 0;
    while i < text.len() {
        let rest = &text[i..];
        let Some(c) = rest.chars().next() else { break };
        if rest.starts_with("<!--") {
            let n = through(rest, "-->", 4);
            push(out, n, Kind::Comment);
            i += n;
        } else if rest.starts_with("<!") || rest.starts_with("<?") {
            let n = through(rest, ">", 2);
            push(out, n, Kind::Keyword);
            i += n;
        } else if c == '<' && rest[1..].chars().next().is_some_and(|n| n.is_ascii_alphabetic() || n == '/') {
            let lead = if rest.starts_with("</") { 2 } else { 1 };
            let n = run(&rest[lead..], name_char);
            let name = rest[lead..lead + n].to_ascii_lowercase();
            push(out, lead, Kind::Plain);
            push(out, n, Kind::Tag);
            i += lead + n;
            let mut attr = String::new();
            let mut closed = false;
            while i < text.len() {
                let rest = &text[i..];
                let Some(c) = rest.chars().next() else { break };
                if c == '>' { push(out, 1, Kind::Plain); i += 1; closed = !text[..i].ends_with("/>"); break; }
                if c == '<' { break; }
                if c == '"' || c == '\'' {
                    let end = rest[1..].find(c).map_or(rest.len(), |p| p + 2);
                    if attr == "style" {
                        let inner = if end >= 2 && rest[..end].ends_with(c) { &rest[1..end - 1] } else { &rest[1..end] };
                        push(out, 1, Kind::Str);
                        css(inner, true, out);
                        push(out, end - 1 - inner.len(), Kind::Str);
                    } else {
                        push(out, end, Kind::Str);
                    }
                    i += end;
                } else if name_char(c) {
                    let n = run(rest, |c| name_char(c) || c == '.');
                    if text[..i].trim_end().ends_with('=') { push(out, n, Kind::Str); }
                    else { attr = rest[..n].to_ascii_lowercase(); push(out, n, Kind::Attr); }
                    i += n;
                } else {
                    push(out, c.len_utf8(), Kind::Plain);
                    i += c.len_utf8();
                }
            }
            if closed && lead == 1 && (name == "style" || name == "script") {
                let rest = &text[i..];
                let end = find_close(rest, &name).unwrap_or(rest.len());
                if name == "style" { css(&rest[..end], false, out); } else { script(&rest[..end], out); }
                i += end;
            }
        } else if c == '&' {
            let n = 1 + run(&rest[1..], |c| c.is_ascii_alphanumeric() || c == '#');
            let n = n + usize::from(rest[n..].starts_with(';'));
            push(out, n, Kind::Number);
            i += n;
        } else {
            let n = rest[c.len_utf8()..].find(['<', '&']).map_or(rest.len(), |p| p + c.len_utf8());
            push(out, n, Kind::Plain);
            i += n;
        }
    }
}

// ───────────────────────────── Autocomplete ─────────────────────────────

const TAGS: &str = "a abbr address area article aside audio b base blockquote body br button canvas caption cite code col colgroup data datalist dd del details dfn dialog div dl dt em embed fieldset figcaption figure footer form h1 h2 h3 h4 h5 h6 head header hr html i iframe img input ins kbd label legend li link main map mark menu meta meter nav noscript object ol optgroup option output p picture pre progress q s samp script section select small source span strong style sub summary sup svg table tbody td template textarea tfoot th thead time title tr track u ul var video wbr";
const VOID: &str = "area base br col embed hr img input link meta source track wbr";
const GLOBAL_ATTRS: &str = "class id style title lang dir hidden tabindex draggable contenteditable role aria-label aria-hidden data- onclick onchange oninput onsubmit onload onkeydown onmouseover";
const BOOL_ATTRS: &str = "hidden required disabled readonly checked multiple autofocus selected async defer controls autoplay loop muted novalidate open";

fn attrs(tag: &str) -> &'static str {
    match tag {
        "a" => "href target rel download",
        "img" => "src alt width height loading srcset sizes",
        "input" => "type name value placeholder required disabled readonly checked maxlength minlength min max step pattern autocomplete autofocus accept multiple",
        "button" => "type name value disabled autofocus",
        "form" => "action method enctype autocomplete novalidate target",
        "label" => "for",
        "link" => "rel href type media sizes",
        "meta" => "charset name content http-equiv",
        "script" => "src type defer async",
        "select" => "name required disabled multiple size",
        "option" => "value selected disabled",
        "textarea" => "name rows cols placeholder required disabled readonly maxlength",
        "td" | "th" => "colspan rowspan scope",
        "table" => "border cellpadding cellspacing",
        "iframe" => "src width height title loading allow",
        "video" | "audio" => "src controls autoplay loop muted preload poster width height",
        "source" => "src type media srcset",
        "html" => "lang",
        "details" | "dialog" => "open",
        _ => "",
    }
}

fn attr_values(tag: &str, attr: &str) -> &'static str {
    match (tag, attr) {
        ("input", "type") => "text password email number tel url search date time datetime-local month week checkbox radio file submit reset button hidden color range image",
        ("button", "type") => "button submit reset",
        ("script", "type") => "module text/javascript application/json",
        ("link", "rel") => "stylesheet icon preconnect preload manifest canonical",
        ("a", "rel") => "noopener noreferrer nofollow",
        (_, "target") => "_blank _self _parent _top",
        (_, "method") => "get post dialog",
        (_, "enctype") => "multipart/form-data application/x-www-form-urlencoded text/plain",
        ("meta", "charset") => "UTF-8",
        ("meta", "name") => "viewport description keywords author theme-color",
        (_, "lang") => "id en ar ja jv",
        (_, "dir") => "ltr rtl auto",
        (_, "autocomplete") => "off on name email username current-password new-password",
        (_, "loading") => "lazy eager",
        _ => "",
    }
}

const CSS_PROPS: &str = "align-content align-items align-self animation animation-delay animation-duration aspect-ratio backdrop-filter background background-color background-image background-position background-repeat background-size border border-bottom border-collapse border-color border-left border-radius border-right border-spacing border-style border-top border-width bottom box-shadow box-sizing caret-color clear clip-path color column-gap columns content cursor direction display filter flex flex-basis flex-direction flex-flow flex-grow flex-shrink flex-wrap float font font-family font-size font-style font-weight gap grid grid-area grid-column grid-row grid-template-areas grid-template-columns grid-template-rows height justify-content justify-items justify-self left letter-spacing line-height list-style list-style-type margin margin-bottom margin-left margin-right margin-top max-height max-width min-height min-width object-fit object-position opacity order outline outline-offset overflow overflow-x overflow-y padding padding-bottom padding-left padding-right padding-top place-content place-items pointer-events position resize right row-gap scroll-behavior table-layout text-align text-decoration text-indent text-overflow text-shadow text-transform top transform transform-origin transition user-select vertical-align visibility white-space width word-break word-spacing word-wrap z-index";
const COLORS: &str = "transparent currentColor black white red green blue yellow orange purple pink gray silver maroon navy teal olive lime aqua fuchsia brown gold indigo violet coral salmon crimson tomato skyblue steelblue slategray whitesmoke lightgray darkgray";
const PSEUDO: &str = "hover focus active visited focus-visible focus-within disabled enabled checked first-child last-child nth-child nth-of-type first-of-type last-of-type not root empty before after placeholder selection";
const AT_RULES: &str = "media import keyframes font-face supports container layer charset";

fn css_values(prop: &str) -> &'static str {
    match prop {
        "display" => "block inline inline-block flex inline-flex grid inline-grid none table contents flow-root list-item",
        "position" => "static relative absolute fixed sticky",
        "flex-direction" => "row row-reverse column column-reverse",
        "flex-wrap" => "nowrap wrap wrap-reverse",
        "justify-content" | "align-content" => "flex-start flex-end center space-between space-around space-evenly stretch start end",
        "align-items" | "align-self" | "justify-items" | "justify-self" => "stretch flex-start flex-end center baseline start end",
        "text-align" => "left right center justify start end",
        "font-weight" => "normal bold bolder lighter 100 200 300 400 500 600 700 800 900",
        "font-style" => "normal italic oblique",
        "font-family" => "sans-serif serif monospace cursive system-ui Arial Helvetica Verdana Georgia",
        "text-transform" => "none uppercase lowercase capitalize",
        "text-decoration" => "none underline overline line-through",
        "overflow" | "overflow-x" | "overflow-y" => "visible hidden scroll auto clip",
        "cursor" => "auto default pointer text move wait help crosshair not-allowed grab grabbing",
        "box-sizing" => "border-box content-box",
        "white-space" => "normal nowrap pre pre-wrap pre-line",
        "visibility" => "visible hidden collapse",
        "object-fit" => "fill contain cover none scale-down",
        "background-size" => "cover contain auto",
        "background-repeat" => "repeat no-repeat repeat-x repeat-y",
        "background-position" => "center top bottom left right",
        "border-style" => "none solid dashed dotted double",
        "border" | "border-top" | "border-bottom" | "border-left" | "border-right" | "outline" => "none solid dashed dotted",
        "list-style" | "list-style-type" => "none disc circle square decimal lower-alpha upper-roman",
        "width" | "height" | "min-width" | "min-height" | "max-width" | "max-height" => "auto none fit-content max-content min-content",
        "margin" | "margin-left" | "margin-right" | "margin-top" | "margin-bottom" => "auto",
        "float" => "left right none",
        "clear" => "left right both none",
        "user-select" => "none auto text all",
        "pointer-events" => "none auto",
        "scroll-behavior" => "auto smooth",
        "vertical-align" => "baseline top middle bottom text-top text-bottom",
        _ => "",
    }
}

fn has(list: &str, word: &str) -> bool { list.split_whitespace().any(|w| w == word) }
fn tail(head: &str, f: impl Fn(char) -> bool) -> &str {
    let start = head.char_indices().rev().take_while(|&(_, c)| f(c)).last().map_or(head.len(), |(i, _)| i);
    &head[start..]
}
/// Nama yang mengikuti `marker` di seluruh teks (kelas CSS, id, atau variabel).
fn collect<'a>(text: &'a str, marker: &str) -> Vec<&'a str> {
    text.match_indices(marker).filter_map(|(i, _)| {
        let s = &text[i + marker.len()..];
        let name = &s[..run(s, ident_char)];
        name.starts_with(|c: char| c.is_alphabetic() || c == '_' || c == '-').then_some(name)
    }).collect()
}
fn selector_names<'a>(sources: &[&'a str], marker: char) -> Vec<&'a str> {
    let mut out = Vec::new();
    for source in sources {
        // Hanya bagian selector: potongan yang diakhiri `{`.
        for chunk in source.split_inclusive(['{', '}', ';', '>']).filter(|c| c.ends_with('{')) {
            out.extend(collect(chunk, marker.encode_utf8(&mut [0; 4])));
        }
    }
    out
}

/// Kumpulkan saran yang cocok dengan `prefix`, tanpa duplikat dan tanpa kata yang sudah lengkap.
fn pick<'a>(words: impl IntoIterator<Item = &'a str>, prefix: &str, make: impl Fn(&str) -> (String, usize)) -> Vec<Suggestion> {
    let lower = prefix.to_lowercase();
    let mut seen = std::collections::HashSet::new();
    let mut found: Vec<&str> = words.into_iter()
        .filter(|w| w.to_lowercase().starts_with(&lower) && seen.insert(*w)).collect();
    // Persis dulu, lalu yang terpendek (`di` memberi `div` sebelum `dialog`).
    if !prefix.is_empty() { found.sort_by_key(|w| (!w.eq_ignore_ascii_case(prefix), w.len())); }
    let mut out: Vec<Suggestion> = found.into_iter().take(12).map(|w| {
        let (insert, back) = make(w);
        Suggestion { label: w.to_string(), insert, back, replace: prefix.chars().count(), enter: true }
    }).collect();
    // Saran yang tidak mengubah apa pun dibuang, agar Enter tidak terganggu.
    if out.len() == 1 && out[0].back == 0 && out[0].insert.eq_ignore_ascii_case(prefix) { out.clear(); }
    out
}
fn plain(w: &str) -> (String, usize) { (w.to_string(), 0) }

pub fn suggest_css(head: &str, after: &str, sources: &[&str], inline: bool, force: bool) -> Vec<Suggestion> {
    let b = head.as_bytes();
    let (mut i, mut depth, mut start, mut quote) = (0, usize::from(inline), 0, 0u8);
    while i < b.len() {
        let c = b[i];
        if quote != 0 { if c == quote || c == b'\n' { quote = 0; } }
        else if c == b'"' || c == b'\'' { quote = c; }
        else if c == b'/' && b.get(i + 1) == Some(&b'*') {
            let Some(end) = head[i + 2..].find("*/") else { return Vec::new() };
            i += end + 4;
            start = i;
            continue;
        } else if matches!(c, b'{' | b'}' | b';') {
            if c == b'{' { depth += 1; } else if c == b'}' { depth = depth.saturating_sub(1); }
            start = i + 1;
        }
        i += 1;
    }
    if quote != 0 { return Vec::new(); }
    let segment = head[start..].trim_start();
    let prefix = tail(head, ident_char);
    let before = &head[..head.len() - prefix.len()];
    if prefix.starts_with(|c: char| c.is_ascii_digit()) || before.ends_with('#') && depth > 0 { return Vec::new(); }
    if before.ends_with('@') { return pick(AT_RULES.split_whitespace(), prefix, plain); }

    if depth > 0 && let Some((prop, _)) = segment.split_once(':') && has(CSS_PROPS, prop.trim()) {
        let prop = prop.trim();
        if prefix.is_empty() && !force && !head.ends_with(": ") { return Vec::new(); }
        if prefix.starts_with("--") || before.ends_with("var(") {
            let vars: Vec<String> = sources.iter().flat_map(|s| collect(s, "--")).map(|v| format!("--{v}")).collect();
            return pick(vars.iter().map(String::as_str), prefix, plain);
        }
        let colored = prop.contains("color") || matches!(prop, "background" | "border" | "outline" | "box-shadow" | "text-shadow" | "border-top" | "border-bottom" | "border-left" | "border-right");
        let extra = if colored { "rgb() rgba() hsl() linear-gradient()" } else { "calc() var()" };
        let words = css_values(prop).split_whitespace()
            .chain(if colored { COLORS } else { "" }.split_whitespace())
            .chain(extra.split_whitespace())
            .chain(["inherit", "initial", "unset"]);
        return pick(words, prefix, |w| (w.to_string(), usize::from(w.ends_with("()"))));
    }

    if depth == 0 || segment.contains(['.', '#', '&', ':', '>']) {
        if before.ends_with('.') { return pick(selector_names(sources, '.').into_iter().chain(sources.iter().flat_map(|s| collect(s, "class=\""))), prefix, plain); }
        if prefix.is_empty() && !force { return Vec::new(); }
        if before.ends_with(':') { return pick(PSEUDO.split_whitespace(), prefix, plain); }
        let mut out = pick(TAGS.split_whitespace(), prefix, plain);
        // Selector: Enter harus tetap membuat baris baru.
        out.iter_mut().for_each(|s| s.enter = false);
        return out;
    }

    if prefix.is_empty() && !force { return Vec::new(); }
    let rest = after.trim_start_matches([' ', '\t']);
    pick(CSS_PROPS.split_whitespace(), prefix, |w| {
        if rest.starts_with(':') { (w.to_string(), 0) }
        else if rest.starts_with(';') { (format!("{w}: "), 0) }
        else { (format!("{w}: ;"), 1) }
    })
}

#[derive(Debug)]
pub enum Context<'a> {
    Text,
    TagName,
    CloseName { open: Vec<String> },
    AttrName { tag: String },
    Value { tag: String, attr: String, typed: &'a str },
    Css(&'a str),
    Script(&'a str),
    Ignore,
}

/// Menentukan posisi kursor (akhir `head`) di dalam dokumen HTML.
pub fn context(head: &str) -> Context<'_> {
    let mut open: Vec<String> = Vec::new();
    let mut i = 0;
    while let Some(p) = head[i..].find('<') {
        i += p;
        let rest = &head[i..];
        if rest.starts_with("<!") || rest.starts_with("<?") {
            let end = if rest.starts_with("<!--") { "-->" } else { ">" };
            let Some(q) = rest[1..].find(end) else { return Context::Ignore };
            i += 1 + q + end.len();
            continue;
        }
        let closing = rest.starts_with("</");
        let lead = if closing { 2 } else { 1 };
        let n = run(&rest[lead..], name_char);
        let name = rest[lead..lead + n].to_ascii_lowercase();
        if lead + n == rest.len() { return if closing { Context::CloseName { open } } else { Context::TagName }; }
        if n == 0 { i += lead; continue; }
        if closing {
            if let Some(q) = open.iter().rposition(|t| *t == name) { open.truncate(q); }
            i += lead + n;
            continue;
        }
        let mut j = i + lead + n;
        let mut attr = String::new();
        let mut wants_value = false;
        let mut ended = false;
        while j < head.len() {
            let rest = &head[j..];
            let Some(c) = rest.chars().next() else { break };
            if c == '>' { ended = true; j += 1; break; }
            if c == '<' { break; }
            if c == '"' || c == '\'' {
                let Some(q) = rest[1..].find(c) else { return Context::Value { tag: name, attr, typed: &rest[1..] } };
                j += q + 2;
                wants_value = false;
            } else if c == '=' { wants_value = true; j += 1; }
            else if c.is_whitespace() || c == '/' { j += c.len_utf8(); }
            else {
                let n = rest.find(|c: char| c.is_whitespace() || matches!(c, '=' | '>' | '<' | '"' | '\'')).unwrap_or(rest.len()).max(c.len_utf8());
                if wants_value {
                    if j + n == head.len() { return Context::Value { tag: name, attr, typed: &rest[..n] }; }
                    wants_value = false;
                } else { attr = rest[..n].to_ascii_lowercase(); }
                j += n;
            }
        }
        if !ended {
            if j >= head.len() { return Context::AttrName { tag: name }; }
            i = j;
            continue;
        }
        let self_closed = head[..j].ends_with("/>");
        i = j;
        if !self_closed && (name == "style" || name == "script") {
            match find_close(&head[i..], &name) {
                Some(q) => i += q,
                None => return if name == "style" { Context::Css(&head[i..]) } else { Context::Script(&head[i..]) },
            }
        }
        if !self_closed && !has(VOID, &name) { open.push(name); }
    }
    Context::Text
}

const BOILERPLATE: (&str, &str) = (
    "<!DOCTYPE html>\n<html lang=\"id\">\n<head>\n  <meta charset=\"UTF-8\">\n  <meta name=\"viewport\" content=\"width=device-width, initial-scale=1.0\">\n  <title>Dokumen</title>\n</head>\n<body>\n  ",
    "\n</body>\n</html>\n",
);

/// Kerangka tag lengkap (tanpa `<`) beserta posisi kursor.
fn skeleton(tag: &str) -> (String, usize) {
    match tag {
        "a" => ("a href=\"\"></a>".into(), 6),
        "img" => ("img src=\"\" alt=\"\">".into(), 9),
        "link" => ("link rel=\"stylesheet\" href=\"\">".into(), 2),
        "meta" => ("meta name=\"\" content=\"\">".into(), 13),
        "input" => ("input type=\"\">".into(), 2),
        t if has(VOID, t) => (format!("{t}>"), 0),
        t => (format!("{t}></{t}>"), t.len() + 3),
    }
}

/// `None` berarti kursor berada di <script>: pemanggil memakai saran JavaScript.
pub fn suggest_html<'a>(head: &'a str, after: &str, sources: &[&str], force: bool) -> Result<Vec<Suggestion>, &'a str> {
    let prefix = tail(head, ident_char);
    let empty = prefix.is_empty();
    Ok(match context(head) {
        Context::Ignore => Vec::new(),
        Context::Script(inner) => return Err(inner),
        Context::Css(inner) => suggest_css(inner, after, sources, false, force),
        Context::TagName => {
            // Sedang mengganti nama tag yang sudah ada: sisipkan namanya saja.
            let existing = after.starts_with(|c: char| c == '>' || c == ' ' || name_char(c));
            pick(TAGS.split_whitespace(), prefix, |w| if existing { plain(w) } else { skeleton(w) })
        }
        Context::CloseName { open } => {
            let close = if after.starts_with('>') { "" } else { ">" };
            pick(open.last().map(String::as_str), prefix, |w| (format!("{w}{close}"), 0))
        }
        Context::AttrName { tag } => {
            if empty && !force || !head[..head.len() - prefix.len()].ends_with(char::is_whitespace) { return Ok(Vec::new()); }
            let words = attrs(&tag).split_whitespace().chain(GLOBAL_ATTRS.split_whitespace());
            pick(words, prefix, |w| {
                if has(BOOL_ATTRS, w) || after.starts_with('=') || w == "data-" { plain(w) } else { (format!("{w}=\"\""), 1) }
            })
        }
        Context::Value { tag, attr, typed } => match attr.as_str() {
            "style" => suggest_css(typed, after, sources, true, force),
            "class" => {
                let word = tail(typed, ident_char);
                pick(selector_names(sources, '.'), word, plain)
            }
            "for" => pick(sources.iter().flat_map(|s| collect(s, "id=\"")), typed, plain),
            _ => pick(attr_values(&tag, &attr).split_whitespace(), typed, plain),
        },
        Context::Text => {
            let abbr = tail(head, |c| ident_char(c) || matches!(c, '.' | '#' | '!'));
            let replace = abbr.chars().count();
            let tab_only = |label: &str, insert: String, back: usize| Suggestion { label: label.into(), insert, back, replace, enter: false };
            if abbr == "!" || abbr == "html:5" {
                return Ok(vec![tab_only("! (kerangka HTML5)", format!("{}{}", BOILERPLATE.0, BOILERPLATE.1), BOILERPLATE.1.len())]);
            }
            // Emmet inti: tag.kelas dan tag#id.
            if let Some(at) = abbr.find(['.', '#']) {
                let (tag, rest) = abbr.split_at(at);
                let tag = if tag.is_empty() { "div" } else { tag };
                let (mark, value) = rest.split_at(1);
                if !has(TAGS, tag) || value.is_empty() || !value.chars().all(ident_char) { return Ok(Vec::new()); }
                let key = if mark == "." { "class" } else { "id" };
                return Ok(vec![tab_only(abbr, format!("<{tag} {key}=\"{value}\"></{tag}>"), tag.len() + 3)]);
            }
            if empty || abbr != prefix { return Ok(Vec::new()); }
            let mut out = pick(TAGS.split_whitespace(), prefix, |w| {
                let (s, back) = skeleton(w);
                (format!("<{s}"), back)
            });
            // Kata yang sudah persis nama tag tetap bisa diperluas dengan Tab.
            if out.is_empty() && has(TAGS, prefix) {
                let (s, back) = skeleton(prefix);
                out.push(tab_only(prefix, format!("<{s}"), back));
            }
            out.iter_mut().for_each(|s| s.enter = false);
            out
        }
    })
}

/// Setelah `>` diketik di akhir tag pembuka, kembalikan tag penutup yang perlu disisipkan.
pub fn auto_close(text: &str, cursor: usize) -> Option<String> {
    let head = text.get(..cursor)?;
    let before = head.strip_suffix('>')?;
    if before.ends_with('/') || before.ends_with('-') || before.ends_with('?') { return None; }
    let tag = match context(before) {
        Context::AttrName { tag } => tag,
        Context::Value { tag, typed, .. } if !before[..before.len() - typed.len()].ends_with(['"', '\'']) => tag,
        Context::TagName => tail(before, name_char).to_ascii_lowercase(),
        _ => return None,
    };
    if tag.is_empty() || !has(TAGS, &tag) || has(VOID, &tag) { return None; }
    let lower = text.to_ascii_lowercase();
    let count = |marker: String| lower.match_indices(&marker).filter(|(i, m)| !lower[i + m.len()..].starts_with(name_char)).count();
    (count(format!("<{tag}")) > count(format!("</{tag}"))).then(|| format!("</{tag}>"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(text: &str, spans: &Spans) -> Vec<(String, Kind)> {
        let mut at = 0;
        spans.iter().map(|&(n, k)| { let s = text[at..at + n].to_string(); at += n; (s, k) }).collect()
    }
    fn html_of(text: &str) -> Vec<(String, Kind)> {
        let mut out = Spans::new();
        html(text, &|s, o| push(o, s.len(), Kind::Plain), &mut out);
        assert_eq!(out.iter().map(|s| s.0).sum::<usize>(), text.len(), "{text:?}");
        kinds(text, &out)
    }
    fn found(parts: &[(String, Kind)], s: &str, k: Kind) -> bool { parts.iter().any(|p| p.0.trim() == s && p.1 == k) }
    /// `|` menandai kursor.
    fn run_at(src: &str) -> Vec<Suggestion> {
        let (head, after) = src.split_once('|').unwrap_or((src, ""));
        let all = format!("{head}{after}");
        suggest_html(head, after, &[&all], false).unwrap_or_default()
    }
    fn css_at(src: &str) -> Vec<Suggestion> {
        let (head, after) = src.split_once('|').unwrap_or((src, ""));
        suggest_css(head, after, &[head], false, false)
    }
    fn apply(src: &str, s: &Suggestion) -> String {
        let (head, after) = src.split_once('|').unwrap_or((src, ""));
        let keep: String = head.chars().take(head.chars().count() - s.replace).collect();
        let cut = s.insert.chars().count() - s.back;
        let a: String = s.insert.chars().take(cut).collect();
        let b: String = s.insert.chars().skip(cut).collect();
        format!("{keep}{a}|{b}{after}")
    }

    #[test]
    fn sorot_html_dan_css_tertanam() {
        let p = html_of("<!DOCTYPE html><div class=\"a\" style=\"color: red\">é &amp; <!-- x --></div><style>.a:hover{margin:0 10px}</style>");
        assert!(found(&p, "<!DOCTYPE html>", Kind::Keyword));
        assert!(found(&p, "div", Kind::Tag));
        assert!(found(&p, "class", Kind::Attr));
        assert!(found(&p, "color", Kind::Prop));
        assert!(found(&p, "red", Kind::Type));
        assert!(found(&p, "&amp;", Kind::Number));
        assert!(found(&p, "<!-- x -->", Kind::Comment));
        assert!(found(&p, ".a", Kind::Attr));
        assert!(found(&p, ":hover", Kind::Keyword));
        assert!(found(&p, "margin", Kind::Prop));
        assert!(found(&p, "10px", Kind::Number));
    }

    #[test]
    fn sorot_css_bersarang() {
        let text = "@media (max-width: 600px) { a:hover { color: #fff !important; } }";
        let mut out = Spans::new();
        css(text, false, &mut out);
        let p = kinds(text, &out);
        assert!(found(&p, "a", Kind::Tag), "{p:?}");
        assert!(found(&p, "color", Kind::Prop));
        assert!(found(&p, "#fff", Kind::Number));
        assert!(found(&p, "!important", Kind::Keyword));
    }

    #[test]
    fn teks_acak_tidak_panic() {
        const PIECES: [&str; 24] = ["<", ">", "/", "\"", "'", "=", "{", "}", ";", ":", "&", "!", "-", ".", "#", " ", "\n", "é", "😀", "style", "script", "div", "/*", "<!--"];
        let mut seed = 0x2545_F491_4F6C_DD1D_u64;
        for _ in 0..4000 {
            let mut s = String::new();
            for _ in 0..30 {
                seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17;
                s.push_str(PIECES[(seed % 24) as usize]);
            }
            html_of(&s);
            let mut out = Spans::new();
            css(&s, seed & 1 == 0, &mut out);
            assert_eq!(out.iter().map(|x| x.0).sum::<usize>(), s.len(), "{s:?}");
            let _ = suggest_html(&s, "", &[&s], true);
            let _ = auto_close(&s, s.len());
        }
    }

    #[test]
    fn saran_html() {
        let src = "<body>\n<di|";
        assert_eq!(apply(src, &run_at(src)[0]), "<body>\n<div>|</div>");
        let src = "<div>\n</|";
        assert_eq!(apply(src, &run_at(src)[0]), "<div>\n</div>|");
        let src = "<a hr|";
        assert_eq!(apply(src, &run_at(src)[0]), "<a href=\"|\"");
        let src = "<ul|";
        assert_eq!(apply(src, &run_at(src)[0]), "<ul>|</ul>");
        assert!(run_at("<input type=\"|").iter().any(|s| s.label == "password"));
        let src = "<style>.kartu{}</style><div class=\"ka|\"";
        assert_eq!(run_at(src)[0].label, "kartu");
        let src = "div.box|";
        assert_eq!(apply(src, &run_at(src)[0]), "<div class=\"box\">|</div>");
        assert!(run_at("!|")[0].insert.starts_with("<!DOCTYPE html>"));
        assert!(run_at("<p>halo </p>\n|").is_empty());
        assert!(run_at("<div>Hello|").is_empty());
        assert!(run_at("<p>a|").iter().all(|s| !s.enter));
    }

    #[test]
    fn saran_css() {
        let src = ".a { dis|";
        assert_eq!(apply(src, &css_at(src)[0]), ".a { display: |;");
        assert!(css_at("a { display: fl|").iter().any(|s| s.label == "flex"));
        assert!(css_at("a { color: |").iter().any(|s| s.label == "red"));
        assert!(css_at("a { display: flex|").is_empty());
        assert!(css_at("a {\n|").is_empty());
        assert!(css_at("a { margin: 10|").is_empty());
        assert!(css_at("a:ho|").iter().any(|s| s.label == "hover"));
        assert!(run_at("<p style=\"col|\"").iter().any(|s| s.label == "color"));
        assert!(run_at("<style>\nbody { back|").iter().any(|s| s.label == "background"));
    }

    #[test]
    fn tag_penutup_otomatis() {
        assert_eq!(auto_close("<div>", 5).as_deref(), Some("</div>"));
        assert_eq!(auto_close("<a href=\"x\">", 12).as_deref(), Some("</a>"));
        assert_eq!(auto_close("<br>", 4), None);
        assert_eq!(auto_close("<img />", 7), None);
        assert_eq!(auto_close("<p></p>", 3), None);
        assert_eq!(auto_close("a > b", 3), None);
        assert_eq!(auto_close("<p title=\"a>", 12), None);
    }
}
