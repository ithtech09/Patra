# Patra — skills.md (Engineering Rules & AI Agent Guidelines)

Dokumen ini adalah panduan wajib bagi pengembang manusia maupun agen kode AI yang berkontribusi pada repositori **Patra Code Editor** (berdasarkan `Patra_arsitektur.md` v1.1 dan `WIREFRAME_APP.pdf`).

---

## 1. Identitas & Batasan Ruang Lingkup
- **Produk:** Patra — Editor kode desktop native tanpa Chromium/Electron/WebView.
- **Stack Utama:** 100% Rust (Edition 2024), `GPUI + wgpu` (Vulkan/Metal/DX12), `cosmic-text` + HarfBuzz + `fontdue`, Tree-sitter (incremental + injection), `tower-lsp`, WASM + Wasmtime, SQLite FTS5 + FST + LMDB.
- **Bahasa Resmi (LOCKED 14):** C, C++, Java, Go, Rust, PHP, JS, TS, React (TSX), Express (JS), JSON, SQL, Python, HTML, CSS.

### Fitur Berstatus DRAFT / TIDAK DIGUNAKAN (v1.0)
- **Git (`libgit2`)** — DRAFT. Jangan aktifkan proses background Git atau CLI Git.
- **Integrated Terminal (`portable-pty` / Alacritty)** — DRAFT. Tombol menu `Terminal` dan shortcut `` Ctrl+` `` tetap non-aktif.
- **AI Chat** — Aktif sebagai pelengkap (opt-in, token milik pengguna). Panggilan API hanya saat pengguna menekan Kirim, di thread terpisah. Tetap dilarang: background Copilot dan pengiriman kode otomatis. **AI Agent** (v1.3.0) aktif opt-in: hanya operasi file di folder proyek, tanpa terminal; lihat docs/AI_AGENT_ARCHITECTURE.md.

---

## 2. Target Performa Wajib (CI Gate)
Setiap PR dan perubahan kode **wajib** menjaga batas performa berikut:
- **Cold Startup:** `< 50ms`
- **Buka File 100MB:** `< 400ms` (wajib `mmap` + streaming)
- **Latency Ketik:** `< 5ms @ 120Hz` (PR otomatis ditolak di CI via Criterion jika melebihi batas)
- **RAM Idle:** `< 60MB` | **RAM Project Besar:** `< 150MB`
- **Search 1 Juta File:** `< 300ms` (ripgrep engine + `memchr` + SIMD + `rayon`)
- **Format 10k Baris:** `< 10ms`

*Aturan Emas:* Fitur yang menjebol angka di atas **harus dibuang atau dipindahkan ke background worker**.

---

## 3. Aturan Arsitektur 5 Proses + Supervisor
1. **MAIN UI Thread (`crates/ui`):**
   - Hanya bertugas menggambar frame (Window, Tabs, Sidebar Minimal, Command Palette, Minimap GPU Shader, Status Bar, Theme One Dark Pro).
   - **HARAM:** I/O disk, parsing teks, `await` lama.
   - Setiap fungsi di UI thread wajib selesai `< 2ms` (pantau dengan `#[track_ui_blocking]`).
2. **EDITOR CORE (`crates/core-buffer`, `crates/core-editor`):**
   - Lock-free thread khusus.
   - Gunakan hybrid **Rope + Piece Table + B-Tree** `O(log n)`, virtual scrolling (render ~50 baris dari 1jt baris), dan Tree-sitter injection untuk embedded language (contoh: HTML + CSS + JS + PHP).
3. **LANGUAGE WORKER (`crates/lsp-client`, `crates/formatter`):**
   - Berjalan di `tokio` async. Crash LSP/formatter tidak boleh menjatuhkan editor.
4. **INDEXER WORKER (`crates/indexer`):**
   - Scan background yang menghormati `.gitignore` dan memblokir file sensitif (`.env`, `id_rsa`, `*.pem`).
5. **EXTENSION HOST (`crates/extension-host`):**
   - WASM + Wasmtime sandbox (bukan Node.js).
6. **SUPERVISOR (`crates/app`):**
   - Bergaya Erlang: auto-restart worker maksimal 3x. Jika UI mati, restart dan pulihkan state dari WAL.

---

## 4. Pedoman Kualitas Kode & Anti-Panic
- **Dilarang `unwrap()` dan `expect()`** di code path pengguna. Wajib gunakan `Result<T, E>` dan enforce `#![deny(clippy::unwrap_used)]`.
- Bungkus eksekusi worker dengan `catch_unwind`, catat log via `tracing`, lalu restart worker.
- **Async vs Thread:** Gunakan `tokio` hanya untuk I/O/LSP/network. Gunakan thread + `rayon` untuk pekerjaan CPU berat (parsing, search). Jangan dicampur.
- **Data Loss = Dosa:** Setiap ketikan harus masuk **WAL (Write-Ahead Log)** dalam `<= 50ms`. Flow format aman: ketik -> WAL -> format di worker -> validasi -> baru tulis ke disk.
- **Caching:** Glyph di-cache di GPU Atlas, index di SQLite, hasil LSP di-cache `500ms`.

---

## 5. Aturan Keamanan (Zero Trust)
- **WASM Sandbox:** Tanpa akses filesystem/jaringan langsung (wajib lewat Capability API & proxy allowlist), tanpa process spawn. Batas **64MB RAM** per ekstensi dan **50ms/tick CPU** (auto-kill jika lewat).
- **Workspace Trust:** Folder baru dari internet wajib masuk *RESTRICTED MODE* (LSP, ekstensi, auto-run mati) sampai pengguna klik Trust.
- **File Security:** Cek magic bytes sebelum parsing (binary -> Hex Viewer). Highlight merah + warning untuk Unicode attack `U+202E`. File `> 500MB` wajib tanya user. Verifikasi SHA256/signature untuk binary LSP.
- **Secrets Protection:** Jangan pernah log isi file ke crash report (hanya stack trace). File `.env`, `id_rsa`, `*.pem` wajib masuk blocklist Indexer.

---

## 6. Struktur Workspace (`patra/`)
```text
patra/
├── crates/
│   ├── app/             # Main, Supervisor, IPC, WAL Recovery
│   ├── ui/              # GPUI, Tabs, Command Palette, Theme One Dark Pro
│   ├── core-buffer/     # Rope, Undo Tree, Fuzz Test
│   ├── core-editor/     # Multi-cursor, Selection, Viewport
│   ├── syntax/          # Tree-sitter, 14 Grammar, Injection HTML/CSS/JS/PHP
│   ├── lsp-client/      # LSP, DAP, 14 Server Manager
│   ├── formatter/       # dprint, ruff, gofmt, rustfmt, clang-format, dll.
│   ├── indexer/         # Search, FTS, Watcher, Blocklist .env (Git = DRAFT)
│   ├── terminal/        # PTY (DRAFT / tidak digunakan di v1.0)
│   ├── extension-host/  # Wasmtime, Capability, Limiter
│   ├── security/        # Workspace Trust, Secrets Scanner, Sandbox
│   ├── settings/        # JSON + TOML, Default Config
│   └── telemetry/       # Local only, opt-in, no code upload
├── themes/              # one-dark-pro.json (Default), One Light Pro, Dimmed
├── extensions/          # Contoh extension .wasm
├── tests/               # fuzz_buffer.rs, property_undo.rs, security_extension_escape.rs
└── benches/             # Criterion benchmark
```

---

## 7. Checklist Pengujian Wajib Sebelum Merge
- [ ] Unit test Buffer, Rope, dan Multi-cursor lolos.
- [ ] Property test: `insert + delete + undo` mengembalikan state awal secara identik.
- [ ] Fuzz test: 1 juta input acak pada Rope & HTML Parser tanpa panic.
- [ ] Security test: `security_extension_escape.rs` gagal menembus sandbox.
- [ ] Benchmark Criterion: latency ketik `< 5ms`, startup `< 50ms`.
- [ ] Lolos `clippy::unwrap_used` dan `cargo audit`.