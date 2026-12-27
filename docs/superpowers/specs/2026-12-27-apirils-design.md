# Apirils — API client ringan (design)

Tanggal: 2026-12-27 · Status: disetujui

## Intent

Pengganti pribadi Postman/EchoAPI. Postman terlalu berat (Electron). Tujuan: binary
kecil, cepat dibuka, RAM rendah, fitur hanya yang dipakai sehari-hari.

## Goals

- Aplikasi desktop native, satu binary (target < 15 MB release, RAM puluhan MB).
- Sidebar kiri: koleksi (folder bersarang + request) dan riwayat.
- Editor request: method, URL, tab Params / Headers / Body (JSON, form-urlencoded, raw) /
  Auth (None, Bearer, Basic).
- Panel response: status, waktu, ukuran, body JSON pretty + bisa dilipat, headers.
- Environment dengan variabel `{{nama}}` (di URL, params, headers, body, auth), pilih
  aktif lewat dropdown.
- Data disimpan sebagai file JSON biasa di satu folder workspace (git-friendly).
- Import koleksi Postman v2.1.
- Request jalan di background; UI tidak freeze; ada Cancel dan timeout.

## Non-goals

Script/test, mock server, kolaborasi/sync cloud, akun, GraphQL, WebSocket, gRPC, export
ke Postman. Bisa ditambah nanti bila dibutuhkan.

## Anti-goals

- Menjadi berat: tidak ada webview/Chromium, tidak ada runtime JS.
- Kehilangan data: penyimpanan harus atomik (tulis ke file sementara lalu rename).

## Approaches

| Pendekatan | Trade-off |
|---|---|
| **egui/eframe (dipilih)** | Native, satu binary kecil, Rust murni. UI immediate-mode, tampilan "tool" bukan polesan web. |
| Tauri | Webview sistem, binary kecil, tapi RAM lebih besar dan UI di HTML/JS. |
| TUI (ratatui) | Paling ringan, tapi tanpa jendela/mouse — tidak seperti Postman. |

Dipilih egui karena paling sesuai tujuan "ringan" dan tetap berjendela.

## Keputusan teknis (call saya)

- Rust stable, crate: `eframe`/`egui`, `reqwest` (blocking, rustls) di thread pekerja,
  `serde`/`serde_json`, `egui_extras` bila perlu untuk syntax/tabel.
- Workspace default: `~/Library/Application Support/apirils/` (dir data OS via `directories`).
  Struktur: `collections/<nama>.json`, `environments/<nama>.json`, `history.json`
  (dibatasi 200 entri terakhir), `state.json` (env aktif, tab terbuka).
- Interpolasi `{{var}}`: variabel tak dikenal dibiarkan apa adanya dan ditandai di UI.
- Import Postman v2.1: method, url, header, body (raw/urlencoded), auth bearer/basic,
  folder; variabel koleksi menjadi environment baru. Fitur yang tidak didukung dilewati
  dengan peringatan.
- Response body besar (> 5 MB) ditampilkan terpotong dengan opsi simpan ke file.

## Diserahkan ke builder

Tata letak detail, shortcut keyboard (minimal Cmd+Enter apirils, Cmd+S simpan), gaya visual.
