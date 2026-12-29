use super::theme;
use crate::http::{DisplayBody, Response};
use eframe::egui::{self, Color32, RichText};
use serde_json::Value;

/// Children shown per JSON object/array before a "… N more" line (keeps huge arrays responsive).
const MAX_CHILDREN: usize = 500;

/// A received response plus its display forms, computed once on arrival (not every frame).
pub struct ResponseView {
    pub resp: Response,
    pub display: DisplayBody,
    /// Pretty-printed JSON for the Raw toggle; `None` when the body isn't JSON.
    pub pretty: Option<String>,
}

impl ResponseView {
    pub fn new(resp: Response) -> Self {
        let display = resp.display();
        let pretty = match &display {
            DisplayBody::Json(v) => serde_json::to_string_pretty(v).ok(),
            _ => None,
        };
        ResponseView { resp, display, pretty }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Body,
    Headers,
}

#[derive(Default)]
pub struct ViewState {
    pub tab: Tab,
    pub raw: bool,
}

pub fn status_color(status: u16) -> Color32 {
    match status {
        200..=299 => Color32::from_rgb(60, 170, 90),
        300..=399 => Color32::from_rgb(70, 130, 220),
        400..=499 => Color32::from_rgb(230, 140, 40),
        _ => Color32::from_rgb(220, 60, 60),
    }
}

pub fn fmt_size(bytes: usize) -> String {
    const KB: f64 = 1024.0;
    let b = bytes as f64;
    if b < KB {
        format!("{bytes} B")
    } else if b < KB * KB {
        format!("{:.1} KB", b / KB)
    } else {
        format!("{:.1} MB", b / KB / KB)
    }
}

pub fn show(ui: &mut egui::Ui, resp: &Option<Result<ResponseView, String>>, in_flight: bool, state: &mut ViewState) {
    if in_flight {
        ui.vertical_centered(|ui| {
            ui.add_space((ui.available_height() * 0.3).max(16.0));
            ui.spinner();
            ui.label("Mengirim…");
        });
        return;
    }
    let view = match resp {
        None => {
            theme::empty_state(ui, "Belum ada response", &format!("Isi URL lalu tekan Send atau {}+Enter.", super::MOD_KEY));
            return;
        }
        Some(Err(e)) => {
            theme::notice(ui, theme::Tone::Error, |ui| {
                ui.label(RichText::new("Request gagal").strong());
                ui.add(egui::Label::new(format!("Error: {e}")).selectable(true));
                if e != "Dibatalkan" {
                    ui.weak("Periksa URL, koneksi internet, atau naikkan timeout.");
                }
            });
            return;
        }
        Some(Ok(v)) => v,
    };
    let r = &view.resp;
    ui.horizontal(|ui| {
        theme::badge(ui, &format!("{} {}", r.status, r.reason), status_color(r.status));
        ui.add_space(4.0);
        ui.weak("Waktu");
        ui.label(format!("{} ms", r.elapsed_ms));
        ui.add_space(4.0);
        ui.weak("Ukuran");
        ui.label(fmt_size(r.size()));
    });
    ui.add_space(6.0);
    let tabs = [(Tab::Body, "Body".to_string()), (Tab::Headers, format!("Headers ({})", r.headers.len()))];
    let tab = state.tab;
    let raw = &mut state.raw;
    theme::tab_bar(ui, &mut state.tab, &tabs, |ui| {
        if ui.button("Simpan ke file…").on_hover_text("Simpan body lengkap ke file").clicked() {
            save_body(&r.body);
        }
        if let Some(text) = copy_text(view, tab)
            && ui.button("Salin").on_hover_text("Salin ke clipboard").clicked()
        {
            ui.ctx().copy_text(text);
        }
        if tab == Tab::Body && view.pretty.is_some() {
            ui.checkbox(raw, "Raw").on_hover_text("Tampilkan JSON sebagai teks");
        }
    });
    ui.add_space(4.0);
    egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| match state.tab {
        Tab::Headers => {
            egui::Grid::new("resp_headers").striped(true).spacing([16.0, 6.0]).show(ui, |ui| {
                for (k, v) in &r.headers {
                    ui.add(egui::Label::new(RichText::new(k).strong()).selectable(true));
                    ui.add(egui::Label::new(v).selectable(true));
                    ui.end_row();
                }
            });
        }
        Tab::Body => match &view.display {
            DisplayBody::Json(v) => {
                if state.raw {
                    code(ui, view.pretty.as_deref().unwrap_or_default());
                } else {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    json_tree(ui, None, v, "$", 0);
                }
            }
            DisplayBody::Text { text, truncated } => {
                if *truncated {
                    theme::notice(ui, theme::Tone::Warn, |ui| {
                        ui.label("Dipotong pada 5 MB — gunakan \"Simpan ke file…\" untuk isi lengkap.");
                    });
                }
                if text.is_empty() {
                    ui.weak("Body kosong.");
                } else {
                    code(ui, text);
                }
            }
            DisplayBody::Binary(n) => {
                ui.label(format!("Binary, {} ({n} bytes). Gunakan \"Simpan ke file…\" untuk membukanya.", fmt_size(*n)));
            }
        },
    });
}

/// What "Salin" copies on the current tab; `None` when there is nothing textual to copy.
fn copy_text(view: &ResponseView, tab: Tab) -> Option<String> {
    match tab {
        Tab::Headers => Some(view.resp.headers.iter().map(|(k, v)| format!("{k}: {v}")).collect::<Vec<_>>().join("\n")),
        Tab::Body => match &view.display {
            DisplayBody::Json(_) => view.pretty.clone(),
            DisplayBody::Text { text, .. } => Some(text.clone()),
            DisplayBody::Binary(_) => None,
        },
    }
}

fn code(ui: &mut egui::Ui, text: &str) {
    let mut text = text;
    ui.add(egui::TextEdit::multiline(&mut text).code_editor().desired_width(f32::INFINITY));
}

fn save_body(body: &[u8]) {
    if let Some(path) = rfd::FileDialog::new().set_file_name("response").save_file()
        && let Err(e) = std::fs::write(&path, body)
    {
        rfd::MessageDialog::new().set_description(format!("Gagal menyimpan: {e}")).show();
    }
}

fn scalar(v: &Value) -> RichText {
    match v {
        Value::String(s) => RichText::new(format!("\"{s}\"")).color(Color32::from_rgb(80, 160, 90)),
        Value::Number(n) => RichText::new(n.to_string()).color(Color32::from_rgb(70, 130, 220)),
        Value::Bool(b) => RichText::new(b.to_string()).color(Color32::from_rgb(200, 120, 40)),
        Value::Null => RichText::new("null").weak(),
        _ => RichText::new(""),
    }
    .monospace()
}

fn json_tree(ui: &mut egui::Ui, key: Option<&str>, v: &Value, path: &str, depth: usize) {
    let prefix = key.map(|k| format!("{k}: ")).unwrap_or_default();
    let total = match v {
        Value::Object(m) => m.len(),
        Value::Array(a) => a.len(),
        _ => 0,
    };
    // Only the shown children are collected; a 1M-item array must not cost 1M allocations per frame.
    let (children, open, close): (Vec<(String, &Value)>, &str, &str) = match v {
        Value::Object(m) => (m.iter().take(MAX_CHILDREN).map(|(k, v)| (format!("\"{k}\""), v)).collect(), "{", "}"),
        Value::Array(a) => (a.iter().take(MAX_CHILDREN).enumerate().map(|(i, v)| (i.to_string(), v)).collect(), "[", "]"),
        _ => {
            ui.horizontal(|ui| {
                ui.monospace(&prefix);
                ui.add(egui::Label::new(scalar(v)).selectable(true));
            });
            return;
        }
    };
    let title = format!("{prefix}{open}{}{close}", if total == 0 { String::new() } else { format!(" {total} ") });
    egui::CollapsingHeader::new(RichText::new(title).monospace())
        .id_salt(path)
        .default_open(depth == 0)
        .show(ui, |ui| {
            for (k, child) in &children {
                json_tree(ui, Some(k), child, &format!("{path}/{k}"), depth + 1);
            }
            if total > MAX_CHILDREN {
                ui.weak(format!("… {} lagi (lihat Raw)", total - MAX_CHILDREN));
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    const TRICKY: &str = r#"{"z":1,"a":12345678901234567890123,"p":1.10}"#;

    #[test]
    fn pretty_view_keeps_key_order_and_exact_numbers() {
        let resp = Response {
            status: 200,
            reason: "OK".into(),
            headers: vec![("content-type".into(), "application/json".into())],
            body: TRICKY.as_bytes().to_vec(),
            elapsed_ms: 1,
        };
        let pretty = ResponseView::new(resp).pretty.unwrap();
        let compact: String = pretty.split_whitespace().collect();
        assert_eq!(compact, TRICKY);
    }

    #[test]
    fn huge_array_draws_fast() {
        let v = Value::Array((0..1_000_000).map(Value::from).collect());
        let mut h = egui_kittest::Harness::builder().build_ui(|ui| {
            json_tree(ui, None, &v, "r", 0);
        });
        h.step(); // warm-up: font atlas
        let t = std::time::Instant::now();
        h.step();
        // Without the MAX_CHILDREN cut this takes minutes; 1 s leaves room for slow CI machines.
        assert!(t.elapsed() < std::time::Duration::from_secs(1), "{:?}", t.elapsed());
    }

    #[test]
    fn sizes() {
        assert_eq!(fmt_size(512), "512 B");
        assert_eq!(fmt_size(2048), "2.0 KB");
        assert_eq!(fmt_size(5 * 1024 * 1024), "5.0 MB");
    }

    #[test]
    fn colors_by_class() {
        assert_eq!(status_color(204), status_color(200));
        assert_ne!(status_color(301), status_color(200));
        assert_ne!(status_color(404), status_color(500));
    }
}
