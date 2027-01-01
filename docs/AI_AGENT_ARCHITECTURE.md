# Arsitektur AI Agent — Patra v1.3.0

## Tujuan dan batas

AI Agent membantu mengelola file di satu folder proyek: melihat, membaca, membuat file/folder, mengubah, dan menghapus. Ia **tidak** punya terminal, tidak bisa menjalankan proyek, dan tidak punya alat jaringan. Proyek dijalankan manual oleh pengguna.

Prinsip: editor utama tetap cepat; agent hanya memakai sumber daya saat ada tugas.

## Komponen

```
crates/ai-agent/           Logika agent (tanpa UI, tanpa pustaka HTTP)
  sandbox.rs               Pembatas folder proyek
  tools.rs                 Operasi file + validasi + cadangan
  protocol.rs              Format tool calling Gemini dan OpenAI
  runner.rs                Loop agent, batas langkah, coba ulang, test
crates/app/src/agent_ui.rs Panel, thread, HTTP, persetujuan
crates/app/src/chat.rs     Pemilih mode "AI Chat" / "AI Agent"
crates/app/src/gui.rs      Hanya: sinkronisasi tab setelah agent menulis
```

Crate agent berbicara dengan aplikasi lewat trait `Host` (`post`, `wait`, `approve`, `event`), sehingga bisa diuji dengan model tiruan.

## Alur satu tugas

```
Pengguna -> panel -> thread agent
   thread: kirim riwayat + daftar alat ke model
   model : minta alat (mis. update_file)
   thread: validasi path di sandbox
   UI    : tampilkan pratinjau, tunggu Setujui/Tolak
   thread: validasi ulang, jalankan, kirim hasil ke model
   ...berulang sampai model menjawab tanpa meminta alat
```

UI thread tidak pernah menunggu jaringan. Pesan antar-thread lewat channel.

## Alat

| Alat | Fungsi | Perlu persetujuan |
|---|---|---|
| `list_dir` | Daftar isi (maks 400 entri) | Tidak |
| `read_file` | Baca teks UTF-8 (maks 200 KB) | Tidak |
| `create_file` | File baru, tidak menimpa (maks 512 KB) | Ya* |
| `create_folder` | Folder baru | Ya* |
| `update_file` | Ganti seluruh isi, penulisan atomik | Ya* |
| `delete` | Pindahkan ke cadangan | Selalu |

\* Dilewati bila "Setujui otomatis buat/ubah" dicentang.

## Lapisan keamanan

1. Hanya path relatif; `..`, path absolut, UNC, ADS (`:`), nama perangkat Windows, serta titik/spasi di akhir nama ditolak.
2. Symlink dan junction ditolak; path yang ada dikanonikalkan dan harus tetap di dalam folder proyek.
3. `.env*`, kunci (`*.pem`, `*.key`, `*.pfx`, `*.p12`, `id_rsa*`, `id_ed25519*`), `.npmrc`, `.netrc`, `.ssh`, `.gnupg`, dan `.git` tidak bisa dibaca atau diubah.
4. Akar proyek tidak bisa dihapus. Drive utama dan folder pengguna ditolak sebagai proyek.
5. Hapus dibatasi 500 item / 50 MB; folder berisi file terlindungi ditolak.
6. File yang sedang diedit dan belum disimpan tidak bisa ditimpa agent.
7. Maksimal 25 langkah dan 60 operasi per tugas; tombol **Hentikan** membatalkan.
8. Pengalihan HTTP dimatikan agar token tidak terbawa ke server lain.

## Cadangan

Sebelum `update_file` dan `delete`, versi lama disimpan di `%APPDATA%\Patra\agent-backup\<waktu>\`. Pemulihan dilakukan dengan menyalin kembali. Folder ini tidak dibersihkan otomatis.

## Risiko yang tersisa

- Isi file yang dibaca agent dikirim ke penyedia AI pilihan Anda. Rahasia yang tertulis di file biasa (mis. `config.js`) ikut terkirim.
- Isi file bisa berisi instruksi jahat (prompt injection). Agent tidak bisa keluar folder, tetapi bisa mengusulkan perubahan yang buruk. Baca pratinjau sebelum menyetujui.
- File yang ditulis agent (mis. skrip build) akan berjalan saat **Anda** menjalankan proyek. Tinjau dulu.
- Pembatas folder ini adalah pemeriksaan di dalam aplikasi, bukan sandbox sistem operasi. Proses lain yang mengganti folder menjadi junction tepat di antara pemeriksaan dan penulisan berada di luar cakupan.

## Performa

Tanpa tugas, tidak ada thread agent yang berjalan dan tidak ada permintaan jaringan. Tidak ada runtime tambahan.

## Uji

```
cargo test -p patra-ai-agent
```
