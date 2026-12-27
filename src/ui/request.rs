use crate::model::*;
use eframe::egui::{self, Color32, RichText};

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Params,
    Headers,
    Body,
    Auth,
}

pub enum Action {
    Send,
    Cancel,
}

/// Editable key/value table with an enabled checkbox per row. Returns true if anything changed.
pub fn kv_table(ui: &mut egui::Ui, id: &str, rows: &mut Vec<KeyValue>) -> bool {
    let mut changed = false;
    let mut remove = None;
    egui::Grid::new(id).num_columns(4).striped(true).show(ui, |ui| {
        for (i, kv) in rows.iter_mut().enumerate() {
            changed |= ui.checkbox(&mut kv.enabled, "").changed();
            changed |= ui.add(egui::TextEdit::singleline(&mut kv.key).hint_text("key").desired_width(180.0)).changed();
            changed |= ui.add(egui::TextEdit::singleline(&mut kv.value).hint_text("value").desired_width(320.0)).changed();
            if ui.small_button("x").on_hover_text("Hapus baris").clicked() {
                remove = Some(i);
            }
            ui.end_row();
        }
    });
    if let Some(i) = remove {
        rows.remove(i);
        changed = true;
    }
    if ui.button("+ Tambah").clicked() {
        rows.push(KeyValue::new("", ""));
        changed = true;
    }
    changed
}

fn count(rows: &[KeyValue]) -> String {
    let n = rows.iter().filter(|kv| kv.enabled && !kv.key.is_empty()).count();
    if n == 0 { String::new() } else { format!(" ({n})") }
}

/// Request editor. `unknown` lists `{{vars}}` not defined in the active environment.
pub fn show(ui: &mut egui::Ui, req: &mut Request, unknown: &[String], in_flight: bool, tab: &mut Tab) -> Option<Action> {
    let mut action = None;
    ui.horizontal(|ui| {
        ui.add(egui::TextEdit::singleline(&mut req.name).hint_text("Nama request").desired_width(f32::INFINITY));
    });
    ui.horizontal(|ui| {
        egui::ComboBox::from_id_salt("method")
            .width(90.0)
            .selected_text(RichText::new(req.method.as_str()).strong())
            .show_ui(ui, |ui| {
                for m in Method::ALL {
                    ui.selectable_value(&mut req.method, m, m.as_str());
                }
            })
            .response
            .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::ComboBox, true, "Method"));
        let button_w = 80.0;
        let url = egui::TextEdit::singleline(&mut req.url)
            .hint_text("https://api.example.com/users  atau  {{base}}/users")
            .desired_width(ui.available_width() - button_w - ui.spacing().item_spacing.x);
        let url_resp = ui.add(url);
        if url_resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !in_flight {
            action = Some(Action::Send);
        }
        if in_flight {
            if ui.add_sized([button_w, 20.0], egui::Button::new("Cancel")).clicked() {
                action = Some(Action::Cancel);
            }
        } else if ui
            .add_sized([button_w, 20.0], egui::Button::new(RichText::new("Send").strong()))
            .on_hover_text("Cmd+Enter")
            .clicked()
        {
            action = Some(Action::Send);
        }
    });
    if !unknown.is_empty() {
        ui.colored_label(
            Color32::from_rgb(230, 140, 40),
            format!("Variabel tidak dikenal: {}", unknown.iter().map(|v| format!("{{{{{v}}}}}")).collect::<Vec<_>>().join(", ")),
        );
    }
    ui.horizontal(|ui| {
        ui.selectable_value(tab, Tab::Params, format!("Params{}", count(&req.params)));
        ui.selectable_value(tab, Tab::Headers, format!("Headers{}", count(&req.headers)));
        ui.selectable_value(tab, Tab::Body, "Body");
        ui.selectable_value(tab, Tab::Auth, "Auth");
    });
    ui.separator();
    egui::ScrollArea::vertical().id_salt("req_scroll").auto_shrink([false, false]).show(ui, |ui| match tab {
        Tab::Params => {
            kv_table(ui, "params", &mut req.params);
        }
        Tab::Headers => {
            kv_table(ui, "headers", &mut req.headers);
        }
        Tab::Body => body_editor(ui, &mut req.body),
        Tab::Auth => auth_editor(ui, &mut req.auth),
    });
    action
}

fn body_editor(ui: &mut egui::Ui, body: &mut Body) {
    let kind = match body {
        Body::None => 0,
        Body::Json(_) => 1,
        Body::Form(_) => 2,
        Body::Raw { .. } => 3,
    };
    let mut new_kind = kind;
    ui.horizontal(|ui| {
        for (i, label) in ["None", "JSON", "Form", "Raw"].into_iter().enumerate() {
            ui.radio_value(&mut new_kind, i, label);
        }
    });
    if new_kind != kind {
        // Carry text across JSON <-> Raw so switching modes never loses what was typed.
        let text = match std::mem::replace(body, Body::None) {
            Body::Json(t) | Body::Raw { text: t, .. } => t,
            _ => String::new(),
        };
        *body = match new_kind {
            1 => Body::Json(text),
            2 => Body::Form(Vec::new()),
            3 => Body::Raw { content_type: "text/plain".into(), text },
            _ => Body::None,
        };
    }
    match body {
        Body::None => {
            ui.weak("Request ini tidak punya body.");
        }
        Body::Json(text) => {
            ui.horizontal(|ui| {
                if ui.button("Rapikan").clicked() {
                    match serde_json::from_str::<serde_json::Value>(text) {
                        Ok(v) => *text = serde_json::to_string_pretty(&v).unwrap_or_else(|_| text.clone()),
                        Err(e) => {
                            ui.colored_label(Color32::from_rgb(220, 60, 60), format!("JSON tidak valid: {e}"));
                        }
                    }
                }
            });
            ui.add(egui::TextEdit::multiline(text).code_editor().desired_rows(14).desired_width(f32::INFINITY));
        }
        Body::Form(rows) => {
            kv_table(ui, "form", rows);
        }
        Body::Raw { content_type, text } => {
            ui.horizontal(|ui| {
                ui.label("Content-Type:");
                ui.text_edit_singleline(content_type);
            });
            ui.add(egui::TextEdit::multiline(text).code_editor().desired_rows(14).desired_width(f32::INFINITY));
        }
    }
}

fn auth_editor(ui: &mut egui::Ui, auth: &mut Auth) {
    let kind = match auth {
        Auth::None => 0,
        Auth::Bearer(_) => 1,
        Auth::Basic { .. } => 2,
    };
    let mut new_kind = kind;
    ui.horizontal(|ui| {
        for (i, label) in ["None", "Bearer token", "Basic auth"].into_iter().enumerate() {
            ui.radio_value(&mut new_kind, i, label);
        }
    });
    if new_kind != kind {
        *auth = match new_kind {
            1 => Auth::Bearer(String::new()),
            2 => Auth::Basic { user: String::new(), pass: String::new() },
            _ => Auth::None,
        };
    }
    match auth {
        Auth::None => {}
        Auth::Bearer(token) => {
            ui.horizontal(|ui| {
                ui.label("Token:");
                ui.add(egui::TextEdit::singleline(token).hint_text("{{token}}").desired_width(f32::INFINITY));
            });
        }
        Auth::Basic { user, pass } => {
            egui::Grid::new("basic").show(ui, |ui| {
                ui.label("Username:");
                ui.text_edit_singleline(user);
                ui.end_row();
                ui.label("Password:");
                ui.add(egui::TextEdit::singleline(pass).password(true));
                ui.end_row();
            });
        }
    }
}
