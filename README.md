# Apirils

Pengganti Postman/EchoAPI yang ringan: aplikasi desktop native (Rust + egui), tanpa Electron/webview.

- Ukuran program: **4,0 MB** (`target/release/apirils`, macOS arm64)
- RAM saat idle: **±100 MB** (RSS, termasuk buffer OpenGL)
- Tes: `cargo test` — 77 tes, termasuk 23 tes UI headless (egui_kittest)

## Build & jalankan

```sh
cargo build --release
./target/release/apirils
```

### Pasang sebagai aplikasi macOS

```sh
packaging/bundle-macos.sh            # build + pasang ke /Applications/Apirils.app
packaging/bundle-macos.sh ~/Applications   # atau folder lain
```

Setelah itu Apirils muncul di Launchpad, Spotlight, dan folder Applications. Jalankan ulang skrip ini setiap ada perubahan kode. Ikon ada di `packaging/icon.png` dan digambar ulang dengan `python3 packaging/make_icon.py` (butuh Pillow).

Butuh Rust 1.95 (dipasang otomatis lewat `rust-toolchain.toml` kalau pakai rustup).

## Fitur

- Request: method, URL, Params, Headers, Body (JSON / form / raw), Auth (Bearer / Basic)
- Response: status, waktu, ukuran, JSON rapi yang bisa dilipat, headers, simpan body ke file
- Environment dengan variabel `{{nama}}`; variabel yang belum didefinisikan ditandai
- Koleksi (folder & request) dan riwayat 200 request terakhir
- Import koleksi Postman v2.1 (script, formdata, GraphQL, dan auth lain dilewati dengan peringatan)
- Timeout 30 detik, tombol Cancel; response > 5 MB ditampilkan terpotong

## Shortcut

| Tombol | Aksi |
|---|---|
| ⌘ Enter | Kirim request |
| ⌘ S | Simpan request ke koleksi |
| Klik kanan di koleksi/folder/request | Request baru, folder baru, ganti nama, hapus |
| Klik kanan di entri riwayat | Hapus dari riwayat (tombol "Hapus semua" di atas daftar) |

## Lokasi data

`~/Library/Application Support/apirils/`

```
collections/<nama>.json
environments/<nama>.json
history.json
state.json
```

File JSON biasa, bisa di-backup atau dimasukkan ke git. File yang rusak dilewati dengan peringatan dan tidak ditimpa (`history.json`/`state.json` yang rusak dipindah ke `*.json.corrupt`).
