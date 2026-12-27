<div align="center">

<img src="packaging/icon.png" alt="Ikon Apirils" width="128">

# apirils

API client desktop yang ringan, pengganti Postman/EchoAPI. Native Rust + egui, tanpa Electron atau webview.

<a href="https://github.com/Rilosupriyatno/apirils"><img alt="Rust" src="https://img.shields.io/badge/dibangun_dengan-Rust-informational?style=for-the-badge&logo=rust&logoColor=white"></a>
<a href="LICENSE"><img alt="Lisensi MIT" src="https://img.shields.io/badge/lisensi-MIT-green?style=for-the-badge"></a>
<img alt="Versi" src="https://img.shields.io/badge/versi-0.1.0-2f6feb?style=for-the-badge">
<img alt="macOS" src="https://img.shields.io/badge/macOS-11%2B-black?style=for-the-badge&logo=apple&logoColor=white">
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

## Teknologi

- **Bahasa / platform:** Rust
- **Pustaka utama:** `directories`, `eframe`, `reqwest`, `rfd`, `serde`, `serde_json`

## Prasyarat

- macOS 11 atau lebih baru
- Rust **1.95**, pasang lewat [rustup](https://rustup.rs). Versi yang tepat terpasang otomatis lewat `rust-toolchain.toml`.
- Git

## Memulai

```sh
git clone https://github.com/Rilosupriyatno/apirils.git
cd apirils
```

Build dan pasang sebagai aplikasi macOS:

```sh
packaging/bundle-macos.sh
```

Skrip ini membangun versi rilis, membuat `Apirils.app` lengkap dengan ikon, lalu memasangnya ke `/Applications`. Apirils langsung muncul di tab Aplikasi, Launchpad, dan Spotlight. Kalau Apirils sedang terbuka, skrip menutupnya dengan normal (draf tetap tersimpan) lalu membukanya lagi dengan versi baru. Jalankan skrip yang sama setiap ada pembaruan. Untuk memasang di folder lain: `packaging/bundle-macos.sh ~/Applications`.

Untuk mencoba tanpa memasang: `cargo run --release`.

## Fitur

- **Request:** method, URL, Params, Headers, Body (JSON / form / raw), Auth (Bearer / Basic)
- **Response:** status, waktu, ukuran, JSON rapi yang bisa dilipat, headers, simpan body ke file
- **Environment** dengan variabel `{{nama}}`; variabel yang belum didefinisikan ditandai
- **Koleksi** (folder & request) dan **riwayat** 200 request terakhir, bisa dihapus per entri atau sekaligus
- **Import koleksi Postman v2.1.** Script, formdata, GraphQL, dan jenis auth lain dilewati dengan peringatan.
- **Timeout** yang bisa diatur (default 30 detik) dan tombol **Cancel**; response di atas 5 MB ditampilkan terpotong

## Penggunaan

Buka **Apirils** dari tab Aplikasi atau Spotlight.

| Tombol | Aksi |
|---|---|
| ⌘ Enter | Kirim request |
| ⌘ S | Simpan request ke koleksi |
| Klik kanan di koleksi/folder/request | Request baru, folder baru, ganti nama, hapus |
| Klik kanan di entri riwayat | Hapus dari riwayat ("Hapus semua" ada di atas daftar) |

### Lokasi data

Semua data ada di `~/Library/Application Support/apirils/` sebagai file JSON biasa, jadi bisa di-backup atau dimasukkan ke git:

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

78 tes, termasuk 23 tes UI headless (egui_kittest). Ikon digambar ulang dengan `python3 packaging/make_icon.py` (butuh Pillow).

## Struktur Proyek

- `docs/` — dokumentasi
- `packaging/` — ikon dan skrip pembuat aplikasi macOS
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
