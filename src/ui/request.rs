use super::theme;
use crate::model::*;
use eframe::egui;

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
    Save,
}

/// Editable key/value table with an enabled checkbox per row. Returns true if anything changed.
pub fn kv_table(ui: &mut egui::Ui, id: &str, rows: &mut Vec<KeyValue>, empty: &str) -> bool {
    let mut changed = false;
    let mut remove = None;
    if rows.is_empty() {
        ui.weak(empty);
    } else {
        egui::Grid::new(id).num_columns(4).spacing([8.0, 6.0]).show(ui, |ui| {
            ui.label("");
            ui.small("KEY");
            ui.small("VALUE");
            ui.end_row();
            for (i, kv) in rows.iter_mut().enumerate() {
                let r = ui.checkbox(&mut kv.enabled, "").on_hover_text("Aktif / nonaktif");
                let on = kv.enabled;
                r.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, "Aktif"));
                changed |= r.changed();
                // Fixed ids: rows must keep focus when a warning appears above them, and fixed
                // sizes: a grid cell otherwise only offers last frame's (initially tiny) width.
                let key = egui::TextEdit::singleline(&mut kv.key).id_salt((id, i, "key")).hint_text("nama");
                let r = ui.add_sized([200.0, 24.0], key);
                changed |= labelled(r, "Key", &kv.key).changed();
                let value = egui::TextEdit::singleline(&mut kv.value).id_salt((id, i, "value")).hint_text("nilai");
                let w = (ui.available_width() - 40.0).max(320.0);
                let r = ui.add_sized([w, 24.0], value);
                changed |= labelled(r, "Value", &kv.value).changed();
                if ui.add(egui::Button::new("×").frame(false)).on_hover_text("Hapus baris").clicked() {
                    remove = Some(i);
                }
                ui.end_row();
            }
        });
    }
    if let Some(i) = remove {
        rows.remove(i);
        changed = true;
    }
    ui.add_space(4.0);
    if ui.button("+ Tambah baris").clicked() {
        rows.push(KeyValue::new("", ""));
        changed = true;
    }
    changed
}

/// Gives a text field an accessible name (hint text is not one).
fn labelled(resp: egui::Response, label: &str, value: &str) -> egui::Response {
    resp.widget_info(|| {
        let mut info = egui::WidgetInfo::text_edit(true, "", value, "");
        info.label = Some(label.into());
        info
    });
    resp
}

fn count(rows: &[KeyValue]) -> String {
    let n = rows.iter().filter(|kv| kv.enabled && !kv.key.is_empty()).count();
    if n == 0 { String::new() } else { format!(" ({n})") }
}

/// What the editor header shows next to the request name.
pub struct Header<'a> {
    pub dirty: bool,
    pub saved: bool,
    pub timeout_secs: &'a mut u64,
}

/// Request editor. `unknown` lists `{{vars}}` not defined in the active environment.
pub fn show(
    ui: &mut egui::Ui,
    req: &mut Request,
    unknown: &[String],
    in_flight: bool,
    tab: &mut Tab,
    drafts: &mut Drafts,
    header: Header,
) -> Option<Action> {
    if drafts.request_id != req.id {
        *drafts = Drafts { request_id: req.id.clone(), ..Drafts::default() };
    }
    let mut action = None;
    ui.add_space(6.0);
    // Always drawn, whatever the save state, so the fields below never shift and lose focus.
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let hint = format!("{}+S", super::MOD_KEY);
            if header.dirty {
                let label = if header.saved { "Simpan perubahan" } else { "Simpan ke koleksi" };
                if ui.button(label).on_hover_text(&hint).clicked() {
                    action = Some(Action::Save);
                }
                ui.weak(format!("Belum disimpan ({hint})"));
            } else if header.saved {
                ui.weak("Tersimpan");
            }
            let name = egui::TextEdit::singleline(&mut req.name)
                .id_salt("req_name")
                .hint_text("Nama request")
                .font(egui::FontId::proportional(17.0))
                .frame(egui::Frame::NONE)
                .desired_width(ui.available_width());
            let r = ui.add(name).on_hover_text("Klik untuk mengganti nama");
            labelled(r, "Nama request", &req.name);
        });
    });
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        egui::ComboBox::from_id_salt("method")
            .width(96.0)
            .height(320.0)
            .selected_text(theme::method_text(ui, req.method))
            .show_ui(ui, |ui| {
                for m in Method::ALL {
                    let text = theme::method_text(ui, m);
                    ui.selectable_value(&mut req.method, m, text);
                }
            })
            .response
            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Method"));
        let button_w = 88.0;
        let url = egui::TextEdit::singleline(&mut req.url)
            .id_salt("req_url")
            .hint_text("Masukkan URL, mis. https://api.example.com/users atau {{base}}/users")
            .margin(egui::vec2(8.0, 5.0))
            .desired_width(ui.available_width() - button_w - ui.spacing().item_spacing.x);
        let url_resp = labelled(ui.add(url), "URL", &req.url);
        if url_resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !in_flight {
            action = Some(Action::Send);
        }
        if in_flight {
            if ui.add(egui::Button::new("Cancel").min_size(egui::vec2(button_w, 28.0))).clicked() {
                action = Some(Action::Cancel);
            }
        } else if ui
            .add(theme::primary_button("Send").min_size(egui::vec2(button_w, 28.0)))
            .on_hover_text(format!("Kirim ({}+Enter)", super::MOD_KEY))
            .clicked()
        {
            action = Some(Action::Send);
        }
    });
    if !unknown.is_empty() {
        ui.add_space(2.0);
        let names = unknown.iter().map(|v| format!("{{{{{v}}}}}")).collect::<Vec<_>>().join(", ");
        theme::notice(ui, theme::Tone::Warn, |ui| {
            ui.label(format!("Variabel tidak dikenal: {names}. Tambahkan di environment yang aktif."));
        });
    }
    ui.add_space(6.0);
    let body_label = match &req.body {
        Body::None => "Body".to_string(),
        Body::Json(_) => "Body (JSON)".into(),
        Body::Form(_) => "Body (Form)".into(),
        Body::Raw { .. } => "Body (Raw)".into(),
    };
    let auth_label = match &req.auth {
        Auth::None => "Auth".to_string(),
        Auth::Bearer(_) => "Auth (Bearer)".into(),
        Auth::Basic { .. } => "Auth (Basic)".into(),
    };
    let tabs = [
        (Tab::Params, format!("Params{}", count(&req.params))),
        (Tab::Headers, format!("Headers{}", count(&req.headers))),
        (Tab::Body, body_label),
        (Tab::Auth, auth_label),
    ];
    let timeout = header.timeout_secs;
    theme::tab_bar(ui, tab, &tabs, |ui| {
        // Right-to-left: added in reverse, so it reads "Timeout [30] detik".
        ui.weak("detik");
        let value = *timeout as f64;
        ui.add(egui::DragValue::new(timeout).range(1..=3600))
            .on_hover_text("Batas waktu request. Seret atau klik untuk mengubah.")
            .widget_info(|| {
                let mut info = egui::WidgetInfo::drag_value(true, value);
                info.label = Some("Timeout (detik)".into());
                info
            });
        ui.weak("Timeout");
    });
    ui.add_space(4.0);
    egui::ScrollArea::vertical().id_salt("req_scroll").auto_shrink([false, false]).show(ui, |ui| match tab {
        Tab::Params => {
            kv_table(ui, "params", &mut req.params, "Belum ada query parameter. Tambahkan di sini atau tulis langsung di URL.");
        }
        Tab::Headers => {
            kv_table(ui, "headers", &mut req.headers, "Belum ada header.");
        }
        Tab::Body => body_editor(ui, &mut req.body, drafts),
        Tab::Auth => auth_editor(ui, &mut req.auth, drafts),
    });
    action
}

/// Body/auth values the user switched away from in the open request, so switching back restores them.
#[derive(Default)]
pub struct Drafts {
    request_id: String,
    bodies: [Option<Body>; 4],
    auths: [Option<Auth>; 3],
    /// Last "Rapikan" parse error, shown until the body is edited.
    json_error: Option<String>,
}

fn body_kind(b: &Body) -> usize {
    match b {
        Body::None => 0,
        Body::Json(_) => 1,
        Body::Form(_) => 2,
        Body::Raw { .. } => 3,
    }
}

fn auth_kind(a: &Auth) -> usize {
    match a {
        Auth::None => 0,
        Auth::Bearer(_) => 1,
        Auth::Basic { .. } => 2,
    }
}

/// Switch body type, stashing the old value and restoring any earlier value of the new type.
fn switch_body(body: &mut Body, new_kind: usize, drafts: &mut Drafts) {
    let old = std::mem::replace(body, Body::None);
    // Carry text across JSON <-> Raw when the target type has nothing of its own yet.
    let text = match &old {
        Body::Json(t) | Body::Raw { text: t, .. } => t.clone(),
        _ => String::new(),
    };
    let old_kind = body_kind(&old);
    drafts.bodies[old_kind] = Some(old);
    *body = drafts.bodies[new_kind].take().unwrap_or(match new_kind {
        1 => Body::Json(text),
        2 => Body::Form(Vec::new()),
        3 => Body::Raw { content_type: "text/plain".into(), text },
        _ => Body::None,
    });
}

fn switch_auth(auth: &mut Auth, new_kind: usize, drafts: &mut Drafts) {
    let old = std::mem::replace(auth, Auth::None);
    let old_kind = auth_kind(&old);
    drafts.auths[old_kind] = Some(old);
    *auth = drafts.auths[new_kind].take().unwrap_or(match new_kind {
        1 => Auth::Bearer(String::new()),
        2 => Auth::Basic { user: String::new(), pass: String::new() },
        _ => Auth::None,
    });
}

/// Pretty-prints JSON without reordering keys or rounding numbers
/// (serde_json `preserve_order` + `arbitrary_precision`).
fn tidy_json(text: &str) -> Result<String, serde_json::Error> {
    serde_json::to_string_pretty(&serde_json::from_str::<serde_json::Value>(text)?)
}

fn body_editor(ui: &mut egui::Ui, body: &mut Body, drafts: &mut Drafts) {
    let kind = body_kind(body);
    let mut new_kind = kind;
    let mut body_label = None;
    ui.horizontal(|ui| {
        body_label = Some(ui.weak("Body").id);
        for (i, label) in ["None", "JSON", "Form", "Raw"].into_iter().enumerate() {
            ui.selectable_value(&mut new_kind, i, label);
        }
    });
    let body_label = body_label.unwrap();
    ui.add_space(4.0);
    if new_kind != kind {
        switch_body(body, new_kind, drafts);
    }
    match body {
        Body::None => {
            ui.weak("Request ini tidak mengirim body. Pilih JSON, Form, atau Raw di atas.");
        }
        Body::Json(text) => {
            ui.horizontal(|ui| {
                if ui.button("Rapikan").on_hover_text("Format ulang JSON dengan indentasi").clicked() {
                    match tidy_json(text) {
                        Ok(t) => {
                            *text = t;
                            drafts.json_error = None;
                        }
                        Err(e) => drafts.json_error = Some(format!("JSON tidak valid: {e}")),
                    }
                }
                if let Some(e) = &drafts.json_error {
                    ui.colored_label(ui.visuals().error_fg_color, e);
                }
            });
            if ui.add(egui::TextEdit::multiline(text).id_salt("body_text").code_editor().desired_rows(14).desired_width(f32::INFINITY)).labelled_by(body_label).changed() {
                drafts.json_error = None;
            }
        }
        Body::Form(rows) => {
            kv_table(ui, "form", rows, "Belum ada field form.");
        }
        Body::Raw { content_type, text } => {
            ui.horizontal(|ui| {
                ui.label("Content-Type:");
                ui.add(egui::TextEdit::singleline(content_type).id_salt("raw_ctype"));
            });
            ui.add(egui::TextEdit::multiline(text).id_salt("body_text").code_editor().desired_rows(14).desired_width(f32::INFINITY)).labelled_by(body_label);
        }
    }
}

fn auth_editor(ui: &mut egui::Ui, auth: &mut Auth, drafts: &mut Drafts) {
    let kind = auth_kind(auth);
    let mut new_kind = kind;
    ui.horizontal(|ui| {
        ui.weak("Jenis");
        for (i, label) in ["None", "Bearer token", "Basic auth"].into_iter().enumerate() {
            ui.selectable_value(&mut new_kind, i, label);
        }
    });
    ui.add_space(4.0);
    if new_kind != kind {
        switch_auth(auth, new_kind, drafts);
    }
    match auth {
        Auth::None => {
            ui.weak("Tanpa autentikasi. Header Authorization juga bisa diisi manual di tab Headers.");
        }
        Auth::Bearer(token) => {
            ui.horizontal(|ui| {
                ui.label("Token:");
                ui.add(egui::TextEdit::singleline(token).id_salt("bearer").hint_text("{{token}}").desired_width(f32::INFINITY));
            });
        }
        Auth::Basic { user, pass } => {
            egui::Grid::new("basic").spacing([10.0, 8.0]).show(ui, |ui| {
                ui.label("Username:");
                ui.add(egui::TextEdit::singleline(user).id_salt("basic_user").desired_width(280.0));
                ui.end_row();
                ui.label("Password:");
                ui.add(egui::TextEdit::singleline(pass).id_salt("basic_pass").password(true).desired_width(280.0));
                ui.end_row();
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tidy_json_keeps_key_order_and_exact_numbers() {
        let tidy = tidy_json(r#"{"z":1,"a":12345678901234567890123,"p":1.10}"#).unwrap();
        let compact: String = tidy.split_whitespace().collect();
        assert_eq!(compact, r#"{"z":1,"a":12345678901234567890123,"p":1.10}"#);
        assert!(tidy_json("{bad").is_err());
    }

    #[test]
    fn body_kind_switch_round_trips_input() {
        let mut d = Drafts::default();
        let mut body = Body::Json("{\"a\":1}".into());
        switch_body(&mut body, 2, &mut d); // -> Form
        assert_eq!(body, Body::Form(Vec::new()));
        if let Body::Form(rows) = &mut body {
            rows.push(KeyValue { key: "k".into(), value: "v".into(), enabled: true });
        }
        switch_body(&mut body, 0, &mut d); // -> None
        switch_body(&mut body, 1, &mut d); // back to JSON
        assert_eq!(body, Body::Json("{\"a\":1}".into()));
        switch_body(&mut body, 2, &mut d); // back to Form
        let Body::Form(rows) = &body else { panic!() };
        assert_eq!(rows[0].key, "k");
        // JSON <-> Raw still carries text when Raw has no draft of its own.
        let mut d = Drafts::default();
        let mut body = Body::Json("x".into());
        switch_body(&mut body, 3, &mut d);
        assert_eq!(body, Body::Raw { content_type: "text/plain".into(), text: "x".into() });
    }

    #[test]
    fn auth_kind_switch_round_trips_credentials() {
        let mut d = Drafts::default();
        let mut auth = Auth::Bearer("tok".into());
        switch_auth(&mut auth, 2, &mut d);
        assert_eq!(auth, Auth::Basic { user: String::new(), pass: String::new() });
        switch_auth(&mut auth, 0, &mut d);
        switch_auth(&mut auth, 1, &mut d);
        assert_eq!(auth, Auth::Bearer("tok".into()));
    }
}
