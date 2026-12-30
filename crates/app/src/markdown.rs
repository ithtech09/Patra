//! Tampilan Markdown ringan untuk jawaban AI: blok kode disorot seperti di editor.
use eframe::egui::{self, text::LayoutJob, FontFamily, FontId, RichText, TextFormat};

#[derive(Debug, PartialEq)]
pub enum Block<'a> { Text(&'a str), Code { lang: &'a str, code: &'a str } }

pub fn blocks(source: &str) -> Vec<Block<'_>> {
    let mut out = Vec::new();
    let (mut start, mut at) = (0, 0);
    let mut fence: Option<(&str, &str)> = None;
    for line in source.split_inclusive('\n') {
        let trimmed = line.trim();
        match fence {
            None if trimmed.starts_with("```") || trimmed.starts_with("~~~") => {
                if !source[start..at].trim().is_empty() { out.push(Block::Text(source[start..at].trim_matches('\n'))); }
                fence = Some((&trimmed[..3], trimmed[3..].trim()));
                start = at + line.len();
            }
            Some((mark, lang)) if trimmed == mark => {
                out.push(Block::Code { lang, code: source[start..at].trim_end_matches(['\n', '\r']) });
                fence = None;
                start = at + line.len();
            }
            _ => {}
        }
        at += line.len();
    }
    let rest = &source[start..];
    match fence {
        Some((_, lang)) => out.push(Block::Code { lang, code: rest.trim_end() }),
        None if !rest.trim().is_empty() => out.push(Block::Text(rest.trim_matches('\n'))),
        None => {}
    }
    out
}

/// Nama bahasa di pagar kode menjadi id bahasa editor.
pub fn language(tag: &str) -> &'static str {
    match tag.to_ascii_lowercase().as_str() {
        "javascript" | "js" | "jsx" | "node" => "js", "typescript" | "ts" => "ts", "tsx" => "tsx",
        "html" | "xml" => "html", "css" => "css", "php" => "php", "python" | "py" => "python", "rust" | "rs" => "rust",
        "go" => "go", "java" => "java", "c" => "c", "cpp" | "c++" => "cpp", "json" => "json", "sql" => "sql", _ => "",
    }
}

/// Teks biasa: judul, daftar, **tebal**, dan `kode`.
fn prose(ui: &mut egui::Ui, text: &str) {
    let size = egui::TextStyle::Body.resolve(ui.style()).size;
    let (normal, strong) = (ui.visuals().text_color(), ui.visuals().strong_text_color());
    let mut job = LayoutJob::default();
    job.wrap.max_width = ui.available_width();
    for (n, line) in text.lines().enumerate() {
        if n > 0 { job.append("\n", 0.0, TextFormat::default()); }
        let hashes = line.len() - line.trim_start_matches('#').len();
        let heading = hashes > 0 && line[hashes..].starts_with(' ');
        let mut line = if heading { &line[hashes + 1..] } else { line };
        let indent = line.len() - line.trim_start().len();
        if let Some(item) = line.trim_start().strip_prefix("* ").or_else(|| line.trim_start().strip_prefix("- ")) {
            job.append(&format!("{}•  ", " ".repeat(indent)), 0.0, TextFormat::simple(FontId::proportional(size), normal));
            line = item;
        }
        for (i, code) in line.split('`').enumerate() {
            if i % 2 == 1 {
                let mut format = TextFormat::simple(FontId::new(size, FontFamily::Monospace), strong);
                format.background = ui.visuals().code_bg_color;
                job.append(code, 0.0, format);
                continue;
            }
            for (j, part) in code.split("**").enumerate() {
                let color = if heading || j % 2 == 1 { strong } else { normal };
                let size = if heading { size + 2.0 } else { size };
                job.append(part, 0.0, TextFormat::simple(FontId::proportional(size), color));
            }
        }
    }
    ui.add(egui::Label::new(job).selectable(true));
}

pub struct CodeStyle<'a> { pub background: egui::Color32, pub highlight: &'a dyn Fn(&str, &str) -> LayoutJob }

pub fn show(ui: &mut egui::Ui, source: &str, style: &CodeStyle) {
    for block in blocks(source) {
        match block {
            Block::Text(text) if !text.is_empty() => prose(ui, text),
            Block::Text(_) => {}
            Block::Code { lang, code } => {
                egui::Frame::none().fill(style.background).rounding(8.0).inner_margin(8.0).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(if lang.is_empty() { "kode" } else { lang }).weak().small());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.small_button("Salin kode").clicked() { ui.output_mut(|o| o.copied_text = code.to_string()); }
                        });
                    });
                    // Baris panjang dibungkus mengikuti lebar panel; "Salin kode" tetap menyalin teks asli.
                    ui.add(egui::Label::new((style.highlight)(code, language(lang))).wrap().selectable(true));
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pisahkan_blok_kode() {
        let got = blocks("Ini:\n\n```php\n<?php\necho 1;\n```\nSelesai");
        assert_eq!(got, [Block::Text("Ini:"), Block::Code { lang: "php", code: "<?php\necho 1;" }, Block::Text("Selesai")]);
        assert_eq!(blocks("```js\nlet a"), [Block::Code { lang: "js", code: "let a" }]);
    }
}
