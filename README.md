# Patra Code Editor v1.0

> *"Secepat Sublime, Sepintar VS Code, Seaman Zed, Tanpa Chromium. Minimal. Ngebut. Stabil."*

**Patra** adalah editor kode desktop native berbasis **100% Rust (Edition 2024)** dengan rancangan arsitektur **5 Proses + Supervisor bergaya Erlang**, **One Dark Pro** sebagai tema default, dan dukungan **14 ekosistem bahasa resmi**.

## Status Fitur v1.0 (Sesuai PRD & `patra_skills.md`)
- **Aktif (In-Scope):**
  - Arsitektur multi-crate (`app`, `ui`, `core-buffer`, `core-editor`, `syntax`, `lsp-client`, `formatter`, `indexer`, `extension-host`, `security`, `settings`, `telemetry`).
  - **Supervisor (Erlang-style):** auto-restart worker maks 3x, menonaktifkan LSP jika crash 3x dengan notifikasi, pemulihan UI dari WAL.
  - **Buffer & Editor Core:** Piece-table/Rope hybrid `O(log n)`, multi-cursor (hingga 10k kursor), virtual scrolling (~50 baris), undo tree, Write-Ahead Log (`<= 50ms`), dan `mmap` untuk file besar.
  - **14 Bahasa Terkunci:** C, C++, Java, Go, Rust, PHP, JS/Express, TS, React (TSX), JSON, SQL, Python, HTML, CSS.
  - **Zero Trust Security:** Workspace Trust (`RESTRICTED MODE`), deteksi magic bytes (Hex Viewer trigger), peringatan karakter Unicode `U+202E`, batas file `> 500MB`, blocklist secret (`.env`, `id_rsa`, `*.pem`), sandbox WASM (`64MB` RAM / `50ms` CPU tick).
  - **Tema Resmi (3 Tema):** `themes/one-dark-pro.json` (Default), `themes/one-light-pro.json`, `themes/one-dark-pro-dimmed.json`.
- **DRAFT / Non-Aktif (v1.0):**
  - **Git Integration (`libgit2`)** — tombol Activity Bar non-aktif.
  - **Integrated Terminal (`portable-pty`)** — menu `Terminal` & shortcut `` Ctrl+` `` non-aktif.

## AI Chat (pelengkap, non-aktif secara bawaan)
1. Klik ikon AI di Activity Bar, lalu centang **Aktif**.
2. Pilih Gemini atau OpenAI, tempel token API, tulis pertanyaan, tekan Enter.

- Tidak ada Copilot latar belakang: data hanya dikirim saat Anda menekan Kirim.
- Isi file hanya ikut terkirim bila **Sertakan file aktif** dicentang; file rahasia (`.env`, `*.pem`, `id_rsa`) tidak pernah dilampirkan.
- **Simpan token** (opsional) menyimpan token sebagai teks biasa di `%APPDATA%\Patra\`. Jangan centang di komputer bersama.

## Ikon Aplikasi (Aksara Jawa)
Ikon aplikasi Patra terinspirasi dari lengkungan **Aksara Jawa** (`Pa`/Patra) yang dipadukan dengan tanda kurung kode `< ... >` dalam palet One Dark Pro (`#282C34`, `#61AFEF`, `#C678DD`, `#56B6C2`):
- `assets/icons/patra-icon.png` (256x256)
- `assets/icons/patra-icon-512.png` (512x512)
- `assets/icons/patra-icon.ico` (Windows multi-size)
- `assets/icons/patra-icon.svg` (vektor skalabel)

## Menjalankan & Menguji Secara Lokal
Pastikan toolchain Rust Edition 2024 sudah terpasang:
```bash
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D clippy::unwrap_used -D clippy::expect_used
cargo run --package patra-app
```

Benchmark target CI gate (Criterion):
```bash
cargo bench
```

## Catatan Build GPU (`GPUI + wgpu`)
Crate `crates/ui` menyediakan definisi struktur UI lengkap sesuai `WIREFRAME_APP.pdf` (Menu Bar, Activity Bar, Sidebar Explorer, Tab Bar, Editor Area, Minimap, Status Bar, Command Palette) serta loader `theme.json` dan stub renderer siap dihubungkan ke `gpui` / `wgpu` saat dependensi sistem grafis (Vulkan/Metal/DX12) tersedia di mesin target.

## AI Agent (v1.3.0)
Di panel AI, centang **Aktif** lalu pilih **AI Agent**. Agent hanya bekerja di folder proyek yang dibuka, tanpa terminal. Detail: [docs/AI_AGENT_ARCHITECTURE.md](docs/AI_AGENT_ARCHITECTURE.md). Installer: [installer/README.md](installer/README.md).
