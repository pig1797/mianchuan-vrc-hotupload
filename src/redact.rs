pub fn protect_diagnostic_url(url: &str) -> String {
    let Some((base, rest)) = url.split_once('?') else {
        return strip_userinfo(url);
    };
    let (query, frag) = match rest.split_once('#') {
        Some((q, _)) => (q, "#redacted"),
        None => (rest, ""),
    };
    let mut parts = Vec::new();
    for pair in query.split('&') {
        if let Some((k, _v)) = pair.split_once('=') {
            let kl = k.to_ascii_lowercase();
            if is_sensitive_key(&kl) || kl.starts_with("x-amz-") || kl.starts_with("x-goog-") {
                parts.push(format!("{k}=redacted"));
            } else {
                parts.push(pair.to_string());
            }
        } else {
            parts.push(pair.to_string());
        }
    }
    format!("{}?{}{}", strip_userinfo(base), parts.join("&"), frag)
}

fn strip_userinfo(url: &str) -> String {
    if let Some(scheme_idx) = url.find("://") {
        let after_scheme = &url[scheme_idx + 3..];
        let host_end = after_scheme.find('/').unwrap_or(after_scheme.len());
        let authority = &after_scheme[..host_end];
        if let Some(at_pos) = authority.rfind('@') {
            return format!(
                "{}redacted@{}",
                &url[..scheme_idx + 3],
                &after_scheme[at_pos + 1..]
            );
        }
    }
    url.to_string()
}

fn is_sensitive_key(lower_key: &str) -> bool {
    matches!(
        lower_key,
        "password"
            | "passwd"
            | "auth"
            | "twofactorauth"
            | "access_token"
            | "refresh_token"
            | "accesstoken"
            | "refreshtoken"
            | "token"
            | "ticket"
            | "authorization"
            | "cookie"
            | "set-cookie"
            | "privatekey"
            | "secretkey"
            | "apikey"
            | "signature"
            | "sig"
            | "credential"
            | "awsaccesskeyid"
    )
}

pub fn protect_diagnostic_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for token in input.split_inclusive(|c: char| c.is_whitespace() || c == '"' || c == '\'') {
        let trimmed = token.trim_end_matches(|c: char| c.is_whitespace() || c == '"' || c == '\'');
        let suffix = &token[trimmed.len()..];
        if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
            out.push_str(&protect_diagnostic_url(trimmed));
            out.push_str(suffix);
        } else if let Some((k, _)) = trimmed.split_once('=') {
            let kl = k
                .trim_matches(|c: char| !c.is_alphanumeric() && c != '_' && c != '-')
                .to_ascii_lowercase();
            if is_sensitive_key(&kl) {
                out.push_str(k);
                out.push_str("=<redacted>");
                out.push_str(suffix);
            } else {
                out.push_str(token);
            }
        } else {
            out.push_str(token);
        }
    }
    redact_auth_prefix(&out)
}

fn redact_auth_prefix(text: &str) -> String {
    let mut res = text.to_string();
    for prefix in ["Basic ", "Bearer ", "auth=", "twoFactorAuth="] {
        let mut search_from = 0;
        while let Some(pos) = res[search_from..].find(prefix) {
            let start = search_from + pos + prefix.len();
            let end = res[start..]
                .find(|c: char| c.is_whitespace() || c == ';' || c == '"' || c == '\'' || c == ',')
                .map(|i| start + i)
                .unwrap_or(res.len());
            if end > start && &res[start..end] != "<redacted>" {
                res.replace_range(start..end, "<redacted>");
                search_from = start + "<redacted>".len();
            } else {
                search_from = end;
            }
        }
    }
    res
}

pub fn format_log_entry(message: &str) -> String {
    let ts = chrono::Local::now().format("%Y-%m-%d %H:%M:%S%.3f %:z");
    let safe = protect_diagnostic_text(message);
    let prefix = format!("[{ts}] ");
    let normalized = safe.replace("\r\n", "\n").replace('\r', "\n");
    let mut out = String::new();
    for line in normalized.split('\n') {
        out.push_str(&prefix);
        out.push_str(line);
        out.push_str("\r\n");
    }
    out
}
