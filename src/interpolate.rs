use std::collections::HashMap;

enum Seg<'a> {
    Text(&'a str),
    /// `raw` is the full `{{...}}` slice, `name` the trimmed inner text.
    Var { raw: &'a str, name: &'a str },
}

/// Splits `s` into literal text and closed `{{name}}` placeholders.
fn segments(s: &str) -> Vec<Seg<'_>> {
    let mut out = Vec::new();
    let mut rest = s;
    while let Some(start) = rest.find("{{") {
        let Some(len) = rest[start + 2..].find("}}") else { break };
        let end = start + 2 + len + 2;
        out.push(Seg::Text(&rest[..start]));
        out.push(Seg::Var { raw: &rest[start..end], name: rest[start + 2..start + 2 + len].trim() });
        rest = &rest[end..];
    }
    out.push(Seg::Text(rest));
    out
}

/// Replaces `{{name}}` with its value; unknown names stay as written. Not recursive.
pub fn interpolate(s: &str, vars: &HashMap<String, String>) -> String {
    segments(s)
        .into_iter()
        .map(|seg| match seg {
            Seg::Text(t) => t,
            Seg::Var { raw, name } => vars.get(name).map(String::as_str).unwrap_or(raw),
        })
        .collect()
}

/// Names of placeholders in `s` with no value in `vars`, in order of first appearance.
pub fn unknown_vars(s: &str, vars: &HashMap<String, String>) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for seg in segments(s) {
        if let Seg::Var { name, .. } = seg
            && !vars.contains_key(name)
            && !found.iter().any(|f| f == name)
        {
            found.push(name.to_string());
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vars(pairs: &[(&str, &str)]) -> HashMap<String, String> {
        pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    #[test]
    fn replaces_known() {
        let v = vars(&[("base", "http://x"), ("id", "7")]);
        assert_eq!(interpolate("{{base}}/u/{{id}}", &v), "http://x/u/7");
    }

    #[test]
    fn trims_names() {
        let v = vars(&[("token", "abc")]);
        assert_eq!(interpolate("{{ token }}", &v), "abc");
    }

    #[test]
    fn unknown_left_as_is() {
        let v = vars(&[]);
        assert_eq!(interpolate("{{missing}}/a", &v), "{{missing}}/a");
        assert_eq!(unknown_vars("{{missing}}/a/{{missing}}/{{x}}", &v), vec!["missing", "x"]);
    }

    #[test]
    fn unclosed_left_as_is() {
        assert_eq!(interpolate("a{{b", &vars(&[("b", "1")])), "a{{b");
    }

    #[test]
    fn not_recursive() {
        let v = vars(&[("a", "{{b}}"), ("b", "no")]);
        assert_eq!(interpolate("{{a}}", &v), "{{b}}");
    }
}
