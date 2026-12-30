//! Bantuan mengetik: pasangan kurung, indentasi otomatis, dan rapikan indentasi.
//! Semua posisi kursor dihitung dalam karakter.

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Typed { Char(char), Enter, Tab, Backspace }

fn byte(text: &str, chars: usize) -> usize { text.char_indices().nth(chars).map_or(text.len(), |(i, _)| i) }
fn closer(c: char) -> Option<char> { match c { '{' => Some('}'), '(' => Some(')'), '[' => Some(']'), '"' | '\'' | '`' => Some(c), _ => None } }

/// Satuan indentasi: ikuti isi dokumen, jika belum ada pakai standar bahasanya.
pub fn unit(text: &str, lang: &str) -> String {
    let mut smallest = 0;
    for line in text.lines().take(500) {
        if line.starts_with('\t') { return "\t".into(); }
        let n = line.len() - line.trim_start_matches(' ').len();
        // Satu spasi biasanya lanjutan komentar ` * `.
        if n > 1 && n < line.len() && (smallest == 0 || n < smallest) { smallest = n; }
    }
    if smallest > 0 { return " ".repeat(smallest.min(8)); }
    match lang { "go" => "\t".into(), "js" | "ts" | "tsx" | "json" | "html" | "css" => "  ".into(), _ => "    ".into() }
}

/// Terapkan satu ketikan pada seleksi `from..to`. `None` = biarkan editor yang menangani.
/// Mengembalikan seleksi yang baru.
pub fn apply(text: &mut String, from: usize, to: usize, key: Typed, lang: &str) -> Option<(usize, usize)> {
    let (a, b) = (byte(text, from), byte(text, to));
    let prev = text[..a].chars().next_back();
    let next = text[b..].chars().next();
    let line_start = text[..a].rfind('\n').map_or(0, |i| i + 1);
    let head = &text[line_start..a];
    let indent: String = head.chars().take_while(|c| *c == ' ' || *c == '\t').collect();
    match key {
        Typed::Char(c) => {
            if from == to && next == Some(c) && matches!(c, '}' | ')' | ']' | '"' | '\'' | '`') { return Some((from + 1, from + 1)); }
            if c == '}' && from == to && head.len() == indent.len() {
                let step = unit(text, lang);
                let cut = indent.strip_suffix(step.as_str())?.len();
                text.replace_range(line_start + cut..a, "}");
                let at = from - (indent.len() - cut) + 1;
                return Some((at, at));
            }
            let close = closer(c)?;
            // Lifetime Rust dan teks biasa HTML tidak dipasangkan.
            if c == '\'' && matches!(lang, "rust" | "") || c == '`' && !matches!(lang, "js" | "ts" | "tsx" | "go") { return None; }
            if from != to {
                text.insert(b, close);
                text.insert(a, c);
                return Some((from + 1, to + 1));
            }
            let room = next.is_none_or(|n| n.is_whitespace() || "})];,:>".contains(n));
            let quote = close == c;
            if !room || quote && prev.is_some_and(|p| p.is_alphanumeric() || p == c || p == '\\') { return None; }
            text.insert_str(a, &format!("{c}{close}"));
            Some((from + 1, from + 1))
        }
        Typed::Enter => {
            let step = unit(text, lang);
            let before = head.trim_end();
            let opens = before.ends_with(['{', '(', '['])
                || lang == "python" && before.ends_with(':')
                || lang == "html" && opens_tag(before);
            let after = &text[b..];
            let split = opens && (before.chars().next_back().and_then(closer).is_some_and(|c| after.starts_with(c)) || lang == "html" && after.starts_with("</"));
            let inner = if opens { format!("{indent}{step}") } else { indent.clone() };
            let at = from + 1 + inner.chars().count();
            let insert = if split { format!("\n{inner}\n{indent}") } else { format!("\n{inner}") };
            text.replace_range(a..b, &insert);
            Some((at, at))
        }
        Typed::Tab => {
            if from != to { return None; }
            let step = unit(text, lang);
            text.insert_str(a, &step);
            let at = from + step.chars().count();
            Some((at, at))
        }
        Typed::Backspace => {
            if from != to || prev.and_then(closer).is_none() || prev.and_then(closer) != next { return None; }
            text.replace_range(a - 1..a + 1, "");
            Some((from - 1, from - 1))
        }
    }
}

/// Baris berakhir dengan tag pembuka HTML yang punya isi.
fn opens_tag(line: &str) -> bool {
    if !line.ends_with('>') || line.ends_with("/>") || line.ends_with("->") { return false; }
    let Some(i) = line.rfind('<') else { return false };
    let name: String = line[i + 1..].chars().take_while(char::is_ascii_alphanumeric).collect();
    !name.is_empty() && !["br", "hr", "img", "input", "link", "meta", "source", "area", "base", "col", "embed", "track", "wbr"].contains(&name.to_ascii_lowercase().as_str())
}

/// Rapikan indentasi berdasarkan kedalaman kurung. Hanya spasi awal baris yang berubah;
/// isi string multi-baris dan komentar blok tidak disentuh.
pub fn reindent(text: &str, lang: &str) -> Result<String, &'static str> {
    if !matches!(lang, "js" | "ts" | "json" | "css" | "c" | "cpp" | "java" | "rust" | "go" | "php") {
        return Err("Rapikan belum mendukung bahasa ini");
    }
    let step = unit(text, lang);
    // Setiap kurung terbuka: (nomor baris, sudah melewati `case`).
    let mut stack: Vec<(usize, bool)> = Vec::new();
    let (mut quote, mut block) = (None::<char>, false);
    let mut out = String::with_capacity(text.len());
    for (n, raw) in text.split('\n').enumerate() {
        if n > 0 { out.push('\n'); }
        let line = raw.trim_start();
        let inside = quote.is_some() || block;
        if !inside && line.starts_with('<') && !line.starts_with("<?") && !line.starts_with("<<") {
            return Err("Berkas campuran HTML/JSX belum bisa dirapikan");
        }
        if inside {
            out.push_str(raw);
        } else {
            let closing = line.chars().take_while(|c| "})] \t".contains(*c)).filter(|c| "})]".contains(*c)).count();
            let outer = &stack[..stack.len().saturating_sub(closing)];
            let mut lines: Vec<usize> = outer.iter().map(|s| s.0).collect();
            lines.dedup();
            let mut depth = lines.len();
            let label = closing == 0 && (line.starts_with("case ") || line.starts_with("default:"));
            depth += outer.iter().filter(|s| s.1).count();
            if label && outer.last().is_some_and(|s| s.1) { depth -= 1; }
            if line.starts_with('.') && !line.starts_with("..") && lang != "css" { depth += 1; }
            if !line.is_empty() {
                for _ in 0..depth { out.push_str(&step); }
                out.push_str(line);
            }
            if label && let Some(top) = stack.last_mut() { top.1 = true; }
        }
        let mut chars = line.chars().peekable();
        let mut last = None::<char>;
        while let Some(c) = chars.next() {
            if block {
                if c == '*' && chars.peek() == Some(&'/') { chars.next(); block = false; }
            } else if let Some(q) = quote {
                if c == '\\' { chars.next(); } else if c == q { quote = None; }
            } else if c == '/' && chars.peek() == Some(&'/') && lang != "css" || c == '#' && lang == "php" {
                break;
            } else if c == '/' && chars.peek() == Some(&'*') {
                chars.next();
                block = true;
            } else if c == '/' && matches!(lang, "js" | "ts") && last.is_none_or(|p| "(,=:[!&|?{};".contains(p)) {
                // Literal regex: lewati agar kurung di dalamnya tidak dihitung.
                let mut class = false;
                while let Some(r) = chars.next() {
                    match r { '\\' => { chars.next(); } '[' => class = true, ']' => class = false, '/' if !class => break, _ => {} }
                }
            } else if c == '"' || c == '`' || c == '\'' && lang != "rust" || c == '\'' && { let mut look = chars.clone(); look.next() == Some('\\') || look.next() == Some('\'') } {
                quote = Some(c);
            } else if "{([".contains(c) {
                stack.push((n, false));
            } else if "})]".contains(c) {
                stack.pop();
            }
            if !c.is_whitespace() { last = Some(c); }
        }
        // String biasa tidak berlanjut ke baris berikutnya.
        if matches!(quote, Some('"' | '\'')) && !matches!(lang, "rust" | "php") && !line.ends_with('\\') { quote = None; }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]
    use super::*;
    /// `|` menandai kursor.
    fn run(src: &str, key: Typed, lang: &str) -> String {
        let at = src.chars().position(|c| c == '|').expect("kursor");
        let mut text = src.replacen('|', "", 1);
        match apply(&mut text, at, at, key, lang) {
            Some((n, _)) => { text.insert(byte(&text, n), '|'); text }
            None => "-".into(),
        }
    }
    #[test]
    fn pasangan_kurung() {
        assert_eq!(run("f|", Typed::Char('('), "js"), "f(|)");
        assert_eq!(run("if (x) |", Typed::Char('{'), "js"), "if (x) {|}");
        assert_eq!(run("f(|)", Typed::Char(')'), "js"), "f()|");
        assert_eq!(run("a = |", Typed::Char('"'), "js"), "a = \"|\"");
        assert_eq!(run("don|", Typed::Char('\''), "js"), "-");
        assert_eq!(run("&|", Typed::Char('\''), "rust"), "-");
        assert_eq!(run("f(|)", Typed::Backspace, "js"), "f|");
        assert_eq!(run("{\n  a\n  |", Typed::Char('}'), "js"), "{\n  a\n}|");
    }
    #[test]
    fn enter_mengikuti_blok() {
        assert_eq!(run("function a() {|}", Typed::Enter, "js"), "function a() {\n  |\n}");
        assert_eq!(run("if x:|", Typed::Enter, "python"), "if x:\n    |");
        assert_eq!(run("    let a = 1;|", Typed::Enter, "rust"), "    let a = 1;\n    |");
        assert_eq!(run("<div>|</div>", Typed::Enter, "html"), "<div>\n  |\n</div>");
        assert_eq!(run("<br>|", Typed::Enter, "html"), "<br>\n|");
        assert_eq!(run("é {|", Typed::Enter, "css"), "é {\n  |");
    }
    #[test]
    fn rapikan() {
        let src = "function a(x) {\nswitch (x) {\ncase 1:\nreturn \"}\";\ndefault:\nfoo({\nb: /[{]/,\n});\n}\n}";
        let want = "function a(x) {\n  switch (x) {\n    case 1:\n      return \"}\";\n    default:\n      foo({\n        b: /[{]/,\n      });\n  }\n}";
        assert_eq!(reindent(src, "js").as_deref(), Ok(want));
        assert_eq!(reindent("const s = `\n   tetap {\n`;", "js").as_deref(), Ok("const s = `\n   tetap {\n`;"));
        assert_eq!(reindent("fn f<'a>(x: &'a str) {\nlet c = '{';\n}", "rust").as_deref(), Ok("fn f<'a>(x: &'a str) {\n    let c = '{';\n}"));
        assert!(reindent("<div>", "js").is_err());
    }
}
