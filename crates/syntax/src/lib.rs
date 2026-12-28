#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LanguageSpec {
    pub id: &'static str,
    pub display_name: &'static str,
    pub grammar: &'static str,
    pub lsp_server: &'static str,
    pub formatter: &'static str,
    pub tab_size: u8,
    pub extensions: &'static [&'static str],
    pub supports_injection: bool,
}

/// 14 Bahasa Resmi Terkunci pada Patra v1.0 (sesuai PRD & patra_skills.md).
pub const LOCKED_LANGUAGES: &[LanguageSpec] = &[
    LanguageSpec { id: "c", display_name: "C", grammar: "tree-sitter-c", lsp_server: "clangd", formatter: "clang-format", tab_size: 4, extensions: &["c", "h"], supports_injection: false },
    LanguageSpec { id: "cpp", display_name: "C++", grammar: "tree-sitter-cpp", lsp_server: "clangd", formatter: "clang-format", tab_size: 4, extensions: &["cpp", "cc", "cxx", "hpp"], supports_injection: false },
    LanguageSpec { id: "java", display_name: "Java", grammar: "tree-sitter-java", lsp_server: "jdtls", formatter: "google-java-format", tab_size: 4, extensions: &["java"], supports_injection: false },
    LanguageSpec { id: "go", display_name: "Go", grammar: "tree-sitter-go", lsp_server: "gopls", formatter: "gofmt", tab_size: 4, extensions: &["go"], supports_injection: false },
    LanguageSpec { id: "rust", display_name: "Rust", grammar: "tree-sitter-rust", lsp_server: "rust-analyzer", formatter: "rustfmt", tab_size: 4, extensions: &["rs"], supports_injection: false },
    LanguageSpec { id: "php", display_name: "PHP", grammar: "tree-sitter-php", lsp_server: "intelephense", formatter: "php-cs-fixer", tab_size: 4, extensions: &["php", "blade.php"], supports_injection: true },
    LanguageSpec { id: "js", display_name: "JS / Express", grammar: "tree-sitter-javascript", lsp_server: "typescript-language-server", formatter: "dprint", tab_size: 2, extensions: &["js", "mjs", "cjs"], supports_injection: false },
    LanguageSpec { id: "ts", display_name: "TS", grammar: "tree-sitter-typescript", lsp_server: "typescript-language-server", formatter: "dprint", tab_size: 2, extensions: &["ts"], supports_injection: false },
    LanguageSpec { id: "tsx", display_name: "React (TSX)", grammar: "tree-sitter-tsx", lsp_server: "typescript-language-server", formatter: "dprint", tab_size: 2, extensions: &["tsx", "jsx"], supports_injection: true },
    LanguageSpec { id: "json", display_name: "JSON", grammar: "tree-sitter-json", lsp_server: "vscode-json-ls", formatter: "dprint", tab_size: 2, extensions: &["json"], supports_injection: false },
    LanguageSpec { id: "sql", display_name: "SQL", grammar: "tree-sitter-sql", lsp_server: "sqls", formatter: "sqlformat", tab_size: 2, extensions: &["sql"], supports_injection: false },
    LanguageSpec { id: "python", display_name: "Python", grammar: "tree-sitter-python", lsp_server: "pyright + ruff", formatter: "ruff format", tab_size: 4, extensions: &["py"], supports_injection: false },
    LanguageSpec { id: "html", display_name: "HTML", grammar: "tree-sitter-html", lsp_server: "vscode-html-languageserver", formatter: "dprint", tab_size: 2, extensions: &["html", "htm"], supports_injection: true },
    LanguageSpec { id: "css", display_name: "CSS", grammar: "tree-sitter-css", lsp_server: "vscode-css-languageserver", formatter: "dprint", tab_size: 2, extensions: &["css"], supports_injection: false },
];

pub fn detect_language_by_ext(ext: &str) -> Option<&'static LanguageSpec> {
    let lower = ext.to_lowercase();
    LOCKED_LANGUAGES
        .iter()
        .find(|spec| spec.extensions.iter().any(|e| *e == lower))
}

/// Ekspansi Emmet inti untuk HTML/CSS/React (contoh: `div.container`).
pub fn expand_emmet_basic(abbr: &str) -> Option<String> {
    if let Some((tag, class)) = abbr.split_once('.')
        && !tag.is_empty()
        && !class.is_empty()
    {
        return Some(format!("<{tag} class=\"{class}\"></{tag}>"));
    }
    None
}
