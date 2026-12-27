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
            let r = ui.checkbox(&mut kv.enabled, "");
            let on = kv.enabled;
            r.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, "Aktif"));
            changed |= r.changed();
            // Fixed ids: rows must keep focus when a warning appears above them, and fixed
            // sizes: a grid cell otherwise only offers last frame's (initially tiny) width.
            let key = egui::TextEdit::singleline(&mut kv.key).id_salt((id, i, "key")).hint_text("key");
            let r = ui.add_sized([180.0, 20.0], key);
            changed |= labelled(r, "Key", &kv.key).changed();
            let value = egui::TextEdit::singleline(&mut kv.value).id_salt((id, i, "value")).hint_text("value");
            let r = ui.add_sized([320.0, 20.0], value);
            changed |= labelled(r, "Value", &kv.value).changed();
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

/// Request editor. `unknown` lists `{{vars}}` not defined in the active environment.
pub fn show(
    ui: &mut egui::Ui,
    req: &mut Request,
    unknown: &[String],
    in_flight: bool,
    tab: &mut Tab,
    drafts: &mut Drafts,
) -> Option<Action> {
    if drafts.request_id != req.id {
        *drafts = Drafts { request_id: req.id.clone(), ..Drafts::default() };
    }
    let mut action = None;
    ui.horizontal(|ui| {
        let r = ui.add(egui::TextEdit::singleline(&mut req.name).id_salt("req_name").hint_text("Nama request").desired_width(f32::INFINITY));
        labelled(r, "Nama request", &req.name);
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
            .widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, "Method"));
        let button_w = 80.0;
        let url = egui::TextEdit::singleline(&mut req.url)
            .id_salt("req_url")
            .hint_text("https://api.example.com/users  atau  {{base}}/users")
            .desired_width(ui.available_width() - button_w - ui.spacing().item_spacing.x);
        let url_resp = labelled(ui.add(url), "URL", &req.url);
        if url_resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !in_flight {
            action = Some(Action::Send);
        }
        if in_flight {
            if ui.add_sized([button_w, 20.0], egui::Button::new("Cancel")).clicked() {
                action = Some(Action::Cancel);
            }
        } else if ui
            .add_sized([button_w, 20.0], egui::Button::new(RichText::new("Send").strong()))
            .on_hover_text(format!("{}+Enter", super::MOD_KEY))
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
    let body_label = ui.label("Body").id;
    let kind = body_kind(body);
    let mut new_kind = kind;
    ui.horizontal(|ui| {
        for (i, label) in ["None", "JSON", "Form", "Raw"].into_iter().enumerate() {
            ui.radio_value(&mut new_kind, i, label);
        }
    });
    if new_kind != kind {
        switch_body(body, new_kind, drafts);
    }
    match body {
        Body::None => {
            ui.weak("Request ini tidak punya body.");
        }
        Body::Json(text) => {
            ui.horizontal(|ui| {
                if ui.button("Rapikan").clicked() {
                    match tidy_json(text) {
                        Ok(t) => {
                            *text = t;
                            drafts.json_error = None;
                        }
                        Err(e) => drafts.json_error = Some(format!("JSON tidak valid: {e}")),
                    }
                }
                if let Some(e) = &drafts.json_error {
                    ui.colored_label(Color32::from_rgb(220, 60, 60), e);
                }
            });
            if ui.add(egui::TextEdit::multiline(text).id_salt("body_text").code_editor().desired_rows(14).desired_width(f32::INFINITY)).labelled_by(body_label).changed() {
                drafts.json_error = None;
            }
        }
        Body::Form(rows) => {
            kv_table(ui, "form", rows);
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
        for (i, label) in ["None", "Bearer token", "Basic auth"].into_iter().enumerate() {
            ui.radio_value(&mut new_kind, i, label);
        }
    });
    if new_kind != kind {
        switch_auth(auth, new_kind, drafts);
    }
    match auth {
        Auth::None => {}
        Auth::Bearer(token) => {
            ui.horizontal(|ui| {
                ui.label("Token:");
                ui.add(egui::TextEdit::singleline(token).id_salt("bearer").hint_text("{{token}}").desired_width(f32::INFINITY));
            });
        }
        Auth::Basic { user, pass } => {
            egui::Grid::new("basic").show(ui, |ui| {
                ui.label("Username:");
                ui.add(egui::TextEdit::singleline(user).id_salt("basic_user"));
                ui.end_row();
                ui.label("Password:");
                ui.add(egui::TextEdit::singleline(pass).id_salt("basic_pass").password(true));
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
