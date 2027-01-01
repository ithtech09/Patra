# Installer dan tanda tangan

Butuh Rust dan NSIS 3 (`makensis` di PATH).

```powershell
.\build.ps1                          # tanpa tanda tangan
.\build.ps1 -Thumbprint "SIDIK_JARI" # tandatangani exe, uninstaller, dan installer
```

## SmartScreen

Installer tanpa tanda tangan akan tetap diperingatkan SmartScreen. Pilihan:

1. **Microsoft Store (paket MSIX):** ditandatangani ulang oleh Microsoft, tanpa peringatan. Installer NSIS ini bukan paket MSIX.
2. **Sertifikat OV/IV dari CA:** nama penerbit tampil; peringatan masih bisa muncul sampai reputasi terbentuk. Nama penerbit di `patra.nsi` dan `build.rs` sebaiknya disamakan dengan nama di sertifikat.
3. Bila sebuah file keliru dianggap malware, kirim ke Microsoft lewat https://www.microsoft.com/wdsi/filesubmission.
