//! Saran JavaScript/TypeScript dari import: membaca deklarasi di node_modules (hanya membaca,
//! tidak menjalankan apa pun). Untuk analisis tipe penuh tetap gunakan LSP.
use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};

const MAX_FILES: usize = 40;
const MAX_BYTES: u64 = 1024 * 1024;

#[derive(Clone, Debug, PartialEq)]
pub struct Symbol { pub name: String, pub function: bool }

#[derive(Debug, PartialEq)]
pub struct Import { pub spec: String, pub whole: Option<String>, pub named: Vec<(String, String)> }

fn word(c: char) -> bool { c.is_alphanumeric() || c == '_' || c == '$' }
fn ident(s: &str) -> &str { &s[..s.find(|c: char| !word(c)).unwrap_or(s.len())] }
fn quoted(s: &str) -> Option<&str> {
    let s = s.trim_start_matches([' ', '(']);
    let q = s.chars().next().filter(|c| matches!(c, '"' | '\''))?;
    s[1..].split_once(q).map(|p| p.0)
}
/// `{ a, b as c, d: e }` menjadi pasangan (nama asli, nama lokal).
fn bindings(list: &str) -> Vec<(String, String)> {
    list.split(',').filter_map(|part| {
        let part = part.trim().trim_start_matches("type ");
        let (name, alias) = part.split_once(" as ").or_else(|| part.split_once(':')).unwrap_or((part, part));
        let (name, alias) = (ident(name.trim()), ident(alias.trim()));
        (!name.is_empty() && !alias.is_empty()).then(|| (name.into(), alias.into()))
    }).collect()
}

fn clause(left: &str, spec: &str) -> Import {
    let (mut whole, mut named) = (None, Vec::new());
    let mut rest = left.trim();
    if let Some((before, inner)) = rest.split_once('{') {
        named = bindings(inner.split('}').next().unwrap_or(""));
        rest = before.trim().trim_end_matches(',');
    }
    let rest = rest.trim().trim_start_matches("type ");
    let name = rest.split(',').next().unwrap_or("").trim();
    let star = rest.split_once("* as ").map(|p| ident(p.1.trim()));
    let chosen = star.unwrap_or_else(|| ident(name));
    if !chosen.is_empty() { whole = Some(chosen.to_string()); }
    Import { spec: spec.into(), whole, named }
}

pub fn imports(text: &str) -> Vec<Import> {
    let mut out = Vec::new();
    let mut pending = String::new();
    for line in text.lines() {
        let line = line.trim();
        if pending.is_empty() && !(line.starts_with("import ") || line.contains("require(")) { continue; }
        pending.push_str(line);
        pending.push(' ');
        // Import bertingkat: tunggu sampai nama paketnya muncul.
        if pending.len() < 2000 && pending.starts_with("import ") && !pending.contains(['"', '\'']) { continue; }
        let statement = std::mem::take(&mut pending);
        if let Some(body) = statement.strip_prefix("import ") {
            if let Some((left, right)) = body.split_once(" from ") && let Some(spec) = quoted(right.trim_start()) { out.push(clause(left, spec)); }
        } else if let Some((left, right)) = statement.split_once("require(") && let Some(spec) = quoted(right)
            && let Some((decl, _)) = left.split_once('=') {
            let decl = decl.trim().trim_start_matches("const ").trim_start_matches("let ").trim_start_matches("var ");
            out.push(clause(decl, spec));
        }
    }
    out
}

/// Nama yang diekspor satu berkas, beserta `export * from` yang perlu diikuti.
pub fn exports(source: &str) -> (Vec<Symbol>, Vec<String>) {
    let (mut found, mut follow) = (Vec::new(), Vec::new());
    // Gaya `export = x` (tipe lama): anggota `declare namespace` adalah ekspornya.
    let target = source.lines().find_map(|l| l.trim_start().strip_prefix("export = ")).map(ident);
    let assigned = target.is_some();
    let mut push = |name: &str, function: bool| {
        if !name.is_empty() && name != "default" && !found.iter().any(|s: &Symbol| s.name == name) { found.push(Symbol { name: name.into(), function }); }
    };
    for line in source.lines() {
        let line = line.trim_start();
        if let Some(rest) = line.strip_prefix("export * from ") {
            follow.extend(quoted(rest).map(String::from));
            continue;
        }
        if let Some(rest) = line.strip_prefix("exports.").or_else(|| line.strip_prefix("module.exports.")) {
            push(ident(rest), rest.contains("function") || rest.contains("=>"));
            continue;
        }
        let exported = line.starts_with("export ");
        if let Some(list) = line.strip_prefix("export {").or_else(|| line.strip_prefix("module.exports = {")) {
            for (name, alias) in bindings(list.split('}').next().unwrap_or("")) { let _ = name; push(&alias, false); }
            continue;
        }
        if !(exported || assigned) { continue; }
        let mut rest = line;
        for skip in ["export ", "default ", "declare ", "abstract ", "async "] { rest = rest.strip_prefix(skip).unwrap_or(rest); }
        for (kind, function) in [("function ", true), ("function* ", true), ("const ", false), ("let ", false), ("var ", false), ("class ", false), ("interface ", false), ("type ", false), ("enum ", false), ("namespace ", false)] {
            if let Some(name) = rest.strip_prefix(kind) {
                let callable = function || name.contains("=>") || name.contains("= function");
                push(ident(name), callable);
                break;
            }
        }
    }
    // `export = x` berarti x adalah modulnya sendiri, bukan anggotanya.
    found.retain(|s| Some(s.name.as_str()) != target);
    (found, follow)
}

/// Modul bawaan Node, dipakai bila `@types/node` tidak terpasang.
fn builtin(name: &str) -> &'static str {
    match name.trim_start_matches("node:") {
        "fs" => "readFile readFileSync writeFile writeFileSync appendFile appendFileSync existsSync mkdir mkdirSync readdir readdirSync stat statSync unlink unlinkSync rm rmSync rename copyFile createReadStream createWriteStream watch",
        "fs/promises" => "readFile writeFile appendFile mkdir readdir stat unlink rm rename copyFile access",
        "path" => "join resolve basename dirname extname relative normalize parse format isAbsolute",
        "http" | "https" => "createServer request get",
        "os" => "platform arch cpus totalmem freemem homedir tmpdir hostname type release uptime",
        "url" => "parse format resolve fileURLToPath pathToFileURL",
        "util" => "promisify format inspect inherits deprecate",
        "events" => "once on",
        "crypto" => "randomUUID randomBytes createHash createHmac scrypt scryptSync timingSafeEqual",
        "child_process" => "spawn exec execFile fork execSync spawnSync",
        "readline" => "createInterface clearLine cursorTo",
        _ => "",
    }
}
fn global(name: &str) -> &'static str {
    match name {
        "console" => "log error warn info debug table time timeEnd trace group groupEnd",
        "Math" => "abs ceil floor round max min pow sqrt random trunc sign",
        "JSON" => "parse stringify",
        "process" => "env argv exit cwd on nextTick platform stdout stdin",
        _ => "",
    }
}
fn listed(list: &str) -> Vec<Symbol> {
    list.split_whitespace().map(|n| Symbol { name: n.into(), function: !matches!(n, "env" | "argv" | "platform" | "stdout" | "stdin") }).collect()
}

fn file_in(path: PathBuf) -> Option<PathBuf> {
    let text = path.to_string_lossy().into_owned();
    let stem = text.trim_end_matches(".js").trim_end_matches(".mjs").trim_end_matches(".cjs");
    [format!("{stem}.d.ts"), format!("{stem}.d.mts"), format!("{stem}.d.cts"), format!("{text}.ts"), format!("{text}.tsx"), text.clone(), format!("{text}.js"), format!("{text}/index.d.ts"), format!("{text}/index.ts"), format!("{text}/index.js")]
        .into_iter().map(PathBuf::from).find(|p| p.is_file())
}
fn safe(relative: &str) -> bool { Path::new(relative).components().all(|c| matches!(c, Component::Normal(_) | Component::CurDir | Component::ParentDir)) }

/// Berkas deklarasi untuk sebuah import, dicari dari folder berkas ke atas.
pub fn resolve(dir: &Path, spec: &str) -> Option<PathBuf> {
    if !safe(spec) { return None; }
    if spec.starts_with('.') { return file_in(dir.join(spec)); }
    let spec = spec.trim_start_matches("node:");
    let parts = if spec.starts_with('@') { 2 } else { 1 };
    let name: Vec<&str> = spec.split('/').take(parts).collect();
    let name = name.join("/");
    let sub = spec.get(name.len() + 1..).unwrap_or("");
    let types = name.trim_start_matches('@').replace('/', "__");
    for base in dir.ancestors().map(|d| d.join("node_modules")).filter(|d| d.is_dir()) {
        let package = base.join(&name);
        let typed = base.join("@types").join(&types);
        if !builtin(spec).is_empty() && let Some(f) = file_in(base.join("@types/node").join(spec)) { return Some(f); }
        for root in [&package, &typed] {
            if !sub.is_empty() { if let Some(f) = file_in(root.join(sub)) { return Some(f); } continue; }
            let manifest: serde_json::Value = std::fs::read_to_string(root.join("package.json")).ok()
                .and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
            let export = &manifest["exports"]["."];
            let entry = [&manifest["types"], &manifest["typings"], &export["types"], &export["import"]["types"]]
                .into_iter().find_map(|v| v.as_str().filter(|s| safe(s)).and_then(|s| file_in(root.join(s))));
            if entry.is_some() { return entry; }
            // Paket tanpa tipe: pakai @types sebelum membaca kode JavaScript-nya.
            if root == &package && typed.is_dir() { continue; }
            let main = manifest["main"].as_str().filter(|s| safe(s)).unwrap_or("index");
            if let Some(f) = file_in(root.join(main)) { return Some(f); }
        }
    }
    None
}

fn collect(file: &Path, seen: &mut Vec<PathBuf>, out: &mut Vec<Symbol>) {
    if seen.len() >= MAX_FILES || seen.iter().any(|p| p == file) { return; }
    seen.push(file.to_path_buf());
    if std::fs::metadata(file).map_or(true, |m| m.len() > MAX_BYTES) { return; }
    let Ok(source) = std::fs::read_to_string(file) else { return };
    let (symbols, follow) = exports(&source);
    for s in symbols { if !out.iter().any(|o| o.name == s.name) { out.push(s); } }
    let dir = file.parent().unwrap_or(file);
    for spec in follow { if let Some(next) = resolve(dir, &spec) { collect(&next, seen, out); } }
}

#[derive(Default)]
pub struct Index { cache: HashMap<(PathBuf, String), Vec<Symbol>> }

impl Index {
    pub fn symbols(&mut self, dir: Option<&Path>, spec: &str) -> Vec<Symbol> {
        let fallback = || listed(builtin(spec));
        let Some(dir) = dir else { return fallback() };
        let key = (dir.to_path_buf(), spec.to_string());
        if let Some(found) = self.cache.get(&key) { return found.clone(); }
        let mut out = Vec::new();
        if let Some(file) = resolve(dir, spec) { collect(&file, &mut Vec::new(), &mut out); }
        // Hasil kosong tidak disimpan, agar `npm install` berikutnya langsung terbaca.
        if out.is_empty() { return fallback(); }
        self.cache.insert(key, out.clone());
        out
    }

    /// Saran di posisi kursor (akhir `head`). `.0` = hanya anggota objek; `.1` = daftar simbol.
    pub fn suggest(&mut self, dir: Option<&Path>, text: &str, head: &str) -> (bool, Vec<Symbol>) {
        let prefix_len = head.chars().rev().take_while(|c| word(*c)).map(char::len_utf8).sum::<usize>();
        let before = &head[..head.len() - prefix_len];
        let used = imports(text);
        if let Some(owner) = before.strip_suffix('.') {
            let start = owner.len() - owner.chars().rev().take_while(|c| word(*c)).map(char::len_utf8).sum::<usize>();
            let owner = &owner[start..];
            let symbols = match used.iter().find(|i| i.whole.as_deref() == Some(owner)) {
                Some(import) => self.symbols(dir, &import.spec),
                None => listed(global(owner)),
            };
            return (true, symbols);
        }
        // Di dalam `import { ... } from "paket"` atau `const { ... } = require("paket")`.
        let line_start = head.rfind('\n').map_or(0, |i| i + 1);
        let line = text[line_start..].lines().next().unwrap_or("");
        let inside = &head[line_start..];
        if inside.rfind('{') > inside.rfind('}') && let Some(import) = imports(line).first() { return (true, self.symbols(dir, &import.spec)); }

        let mut out: Vec<Symbol> = Vec::new();
        for import in &used {
            let known = if import.named.is_empty() { Vec::new() } else { self.symbols(dir, &import.spec) };
            if let Some(name) = &import.whole { out.push(Symbol { name: name.clone(), function: false }); }
            for (name, alias) in &import.named {
                out.push(Symbol { name: alias.clone(), function: known.iter().any(|s| &s.name == name && s.function) });
            }
        }
        // Fungsi yang dideklarasikan di berkas ini.
        for line in text.lines() {
            let mut rest = line.trim_start();
            for skip in ["export ", "default ", "async "] { rest = rest.strip_prefix(skip).unwrap_or(rest); }
            let name = if let Some(r) = rest.strip_prefix("function ") { ident(r) }
                else if let Some(r) = rest.strip_prefix("const ").or_else(|| rest.strip_prefix("let ")) && (r.contains("=>") || r.contains("= function")) { ident(r) }
                else { "" };
            if !name.is_empty() { out.push(Symbol { name: name.into(), function: true }); }
        }
        (false, out)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]
    use super::*;
    fn names(s: &[Symbol]) -> Vec<&str> { s.iter().map(|x| x.name.as_str()).collect() }

    #[test]
    fn baca_import() {
        let got = imports("import React, { useState as pakai } from 'react';\nimport * as fs from \"fs\";\nconst { join } = require('path');\nconst app = require('express');\nimport {\n  a,\n  b\n} from './x';");
        assert_eq!(got[0].whole.as_deref(), Some("React"));
        assert_eq!(got[0].named, [("useState".into(), "pakai".into())]);
        assert_eq!(got[1].whole.as_deref(), Some("fs"));
        assert_eq!(got[2].named, [("join".into(), "join".into())]);
        assert_eq!(got[3].spec, "express");
        assert_eq!(got[4].named.len(), 2);
    }

    #[test]
    fn fungsi_dari_node_modules() {
        let root = std::env::temp_dir().join(format!("patra-js-{}", std::process::id()));
        let write = |path: &str, body: &str| {
            let p = root.join(path);
            std::fs::create_dir_all(p.parent().expect("induk")).expect("folder");
            std::fs::write(p, body).expect("tulis");
        };
        write("node_modules/pustaka/package.json", r#"{"main":"index.js","types":"index.d.ts"}"#);
        write("node_modules/pustaka/index.d.ts", "export declare function kirim(a: string): void;\nexport const VERSI: string;\nexport * from './lain';\n");
        write("node_modules/pustaka/lain.d.ts", "export function terima(): void;\n");
        write("node_modules/express/index.js", "module.exports = require('./lib');");
        write("node_modules/@types/express/index.d.ts", "declare function e(): void;\ndeclare namespace e {\n  function Router(): void;\n  var json: any;\n}\nexport = e;\n");
        let mut index = Index::default();
        let dir = Some(root.join("src"));
        std::fs::create_dir_all(root.join("src")).expect("src");
        let text = "import * as p from 'pustaka';\nimport { kirim } from 'pustaka';\nconst express = require('express');\np.";
        let (member, got) = index.suggest(dir.as_deref(), text, text);
        assert!(member);
        assert_eq!(names(&got), ["kirim", "VERSI", "terima"]);
        let express = index.symbols(dir.as_deref(), "express");
        assert!(express.iter().any(|s| s.name == "Router" && s.function));
        assert!(!express.iter().any(|s| s.name == "e"));
        let (_, got) = index.suggest(dir.as_deref(), text, "ki");
        assert!(got.iter().any(|s| s.name == "kirim" && s.function));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn modul_bawaan_dan_keamanan() {
        assert!(Index::default().symbols(None, "node:fs").iter().any(|s| s.name == "readFileSync"));
        assert_eq!(resolve(Path::new("."), "/etc/passwd"), None);
    }
}
