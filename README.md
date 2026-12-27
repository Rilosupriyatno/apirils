<div align="center">

<img src="packaging/icon.png" alt="Ikon Apirils" width="128">

# apirils

API client desktop yang ringan, pengganti Postman/EchoAPI, untuk macOS, Windows, dan Linux. Native Rust + egui, tanpa Electron atau webview.

<a href="https://github.com/Rilosupriyatno/apirils"><img alt="Rust" src="https://img.shields.io/badge/dibangun_dengan-Rust-informational?style=for-the-badge&logo=rust&logoColor=white"></a>
<a href="LICENSE"><img alt="Lisensi MIT" src="https://img.shields.io/badge/lisensi-MIT-green?style=for-the-badge"></a>
<img alt="Versi" src="https://img.shields.io/badge/versi-0.1.0-2f6feb?style=for-the-badge">
<img alt="macOS" src="https://img.shields.io/badge/macOS-11%2B-black?style=for-the-badge&logo=apple&logoColor=white">
<img alt="Windows" src="https://img.shields.io/badge/Windows-10%2B-0078D4?style=for-the-badge">
<img alt="Linux" src="https://img.shields.io/badge/Linux-X11_%7C_Wayland-FCC624?style=for-the-badge&logo=linux&logoColor=black">
<a href="https://github.com/Rilosupriyatno/apirils/commits"><img alt="Commit terakhir" src="https://img.shields.io/github/last-commit/Rilosupriyatno/apirils?style=for-the-badge"></a>

**[Memulai](#memulai)** · **[Fitur](#fitur)** · **[Penggunaan](#penggunaan)** · **[Dokumentasi](#dokumentasi)** · **[Kontribusi](#kontribusi)** · **[Lisensi](#lisensi)**

</div>

---

> **Versi saat ini: 0.1.0.**

## Kenapa ringan

Diukur di Mac yang sama: aplikasi dibuka, lalu dibiarkan 10 detik.

| | Apirils | EchoAPI 2.1.6 |
|---|---|---|
| Ukuran aplikasi | **4,4 MB** | 336 MB |
| Jendela muncul | **0,4 detik** | 0,9–2,0 detik |
| Jumlah proses | **1** | 4 |
| RAM saat diam | **±90–100 MB** | 530–670 MB |
| CPU saat diam | **±0%** | 0,1–6% |

Hasil Apirils di ketiga sistem operasi, diuji dengan aplikasi aslinya: buka, kirim request, biarkan diam, tutup.

| | macOS 27 (Apple Silicon) | Windows 11 | Linux (Debian 13, X11) |
|---|---|---|---|
| Ukuran program | 4,1 MB | 4,9 MB | 8,3 MB¹ |
| Jendela muncul | 0,4 detik | 0,4 detik | 0,4–0,8 detik² |
| RAM saat diam | ±90–100 MB | ±82 MB | ±130 MB² |
| CPU saat diam, juga saat kursor ada di kolom teks | 0% | 0% | 0% |

¹ Termasuk dukungan X11 dan Wayland serta dialog file GTK.
² Diuji di container tanpa GPU (rendering software). Dengan GPU biasanya lebih kecil.

## Teknologi

- **Bahasa / platform:** Rust
- **Pustaka utama:** `directories`, `eframe`, `reqwest`, `rfd`, `serde`, `serde_json`

## Prasyarat

- **macOS** 11 atau lebih baru, **Windows** 10/11, atau **Linux** dengan desktop X11 atau Wayland
- Rust **1.95**, pasang lewat [rustup](https://rustup.rs). Versi yang tepat terpasang otomatis lewat `rust-toolchain.toml`.
- Git
- **Windows:** Visual Studio Build Tools dengan "Desktop development with C++" (dibutuhkan semua program Rust di Windows)
- **Linux (Debian/Ubuntu):** `sudo apt install build-essential pkg-config libssl-dev libgtk-3-dev libxkbcommon-dev libwayland-dev`
  (Fedora: `sudo dnf install gcc pkgconf-pkg-config openssl-devel gtk3-devel libxkbcommon-devel wayland-devel`)

## Memulai

```sh
git clone https://github.com/Rilosupriyatno/apirils.git
cd apirils
```

Lalu jalankan installer untuk sistem operasimu. Setiap installer membangun versi rilis, lalu memasang Apirils lengkap dengan ikon, sehingga Apirils langsung muncul di menu aplikasi. Jalankan installer yang sama setiap ada pembaruan.

**macOS**

```sh
packaging/bundle-macos.sh
```

Membuat `Apirils.app` dan memasangnya ke `/Applications`. Apirils langsung muncul di tab Aplikasi, Launchpad, dan Spotlight. Kalau Apirils sedang terbuka, installer menutupnya dengan normal (draf tetap tersimpan) lalu membukanya lagi dengan versi baru. Untuk folder lain: `packaging/bundle-macos.sh ~/Applications`.

**Windows** (PowerShell)

```powershell
powershell -ExecutionPolicy Bypass -File packaging\install-windows.ps1
```

Memasang `apirils.exe` ke `%LOCALAPPDATA%\Programs\Apirils` (tanpa hak admin) dan membuat shortcut di Start Menu. Ikon tertanam di `.exe`, jadi tampil di Start Menu, taskbar, dan Explorer. Tidak ada jendela console di belakang aplikasi.

**Linux**

```sh
packaging/install-linux.sh
```

Memasang ke `~/.local/bin/apirils` beserta ikon dan entri menu (`.desktop`), tanpa `sudo`. Untuk memasang bagi semua pengguna: `sudo PREFIX=/usr/local packaging/install-linux.sh`. Berjalan di X11 maupun Wayland.

Untuk mencoba tanpa memasang: `cargo run --release`.

## Fitur

- **Request:** method, URL, Params, Headers, Body (JSON / form / raw), Auth (Bearer / Basic)
- **Response:** status, waktu, ukuran, JSON rapi yang bisa dilipat, headers, simpan body ke file
- **Environment** dengan variabel `{{nama}}`; variabel yang belum didefinisikan ditandai
- **Koleksi** (folder & request) dan **riwayat** 200 request terakhir, bisa dihapus per entri atau sekaligus
- **Import koleksi Postman v2.1.** Script, formdata, GraphQL, dan jenis auth lain dilewati dengan peringatan.
- **Timeout** yang bisa diatur (default 30 detik) dan tombol **Cancel**; response di atas 5 MB ditampilkan terpotong

## Penggunaan

Buka **Apirils** dari menu aplikasi: tab Aplikasi/Spotlight di macOS, Start Menu di Windows, menu aplikasi desktop di Linux.

| Tombol (macOS / Windows & Linux) | Aksi |
|---|---|
| ⌘ Enter / Ctrl+Enter | Kirim request |
| ⌘ S / Ctrl+S | Simpan request ke koleksi |
| Klik kanan di koleksi/folder/request | Request baru, folder baru, ganti nama, hapus |
| Klik kanan di entri riwayat | Hapus dari riwayat ("Hapus semua" ada di atas daftar) |

### Lokasi data

Semua data disimpan sebagai file JSON biasa, jadi bisa di-backup, dimasukkan ke git, atau disalin antar sistem operasi:

| OS | Folder |
|---|---|
| macOS | `~/Library/Application Support/apirils/` |
| Windows | `%APPDATA%\apirils\data\` |
| Linux | `~/.local/share/apirils/` (atau `$XDG_DATA_HOME/apirils/`) |

Isinya:

```
collections/<nama>.json
environments/<nama>.json
history.json
state.json
```

File yang rusak dilewati dengan peringatan dan tidak ditimpa. `history.json`/`state.json` yang rusak dipindah ke `*.json.corrupt`.

## Pengujian

```sh
cargo test
```

82 tes, termasuk 25 tes UI headless (egui_kittest). Semuanya lolos di macOS, Windows 11, dan Linux (Debian 13).

Ikon digambar ulang dengan `python3 packaging/make_icon.py`, yang menghasilkan `icon.png` (macOS/Linux) dan `icon.ico` (Windows). Butuh Pillow.

## Struktur Proyek

- `docs/` — dokumentasi
- `packaging/` — ikon dan installer untuk macOS, Windows, dan Linux
- `src/` — kode sumber
- `tests/` — pengujian

## Dokumentasi

- [Apirils Implementation Plan](docs/superpowers/plans/2026-12-27-apirils.md)
- [Apirils — API client ringan (design)](docs/superpowers/specs/2026-12-27-apirils-design.md)

## Kontribusi

Kontribusi sangat diterima:

1. Fork repo ini
2. Buat branch fitur: `git checkout -b fitur-baru`
3. Commit perubahan: `git commit -m "Tambah fitur baru"`
4. Push branch: `git push origin fitur-baru`
5. Buka pull request

## Lisensi

Dirilis dengan [lisensi MIT](LICENSE): bebas dipakai, diubah, dan dibagikan, asalkan pemberitahuan hak cipta dan lisensi tetap disertakan.

<div align="center">

<a href="https://star-history.com/#Rilosupriyatno/apirils&Date"><img alt="Riwayat bintang" src="https://api.star-history.com/svg?repos=Rilosupriyatno/apirils&type=Date" width="600"></a>

**Kontributor**

<a href="https://github.com/Rilosupriyatno/apirils/graphs/contributors"><img alt="Kontributor" src="https://contrib.rocks/image?repo=Rilosupriyatno/apirils"></a>

</div>
