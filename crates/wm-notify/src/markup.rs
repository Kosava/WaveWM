// crates/wm-notify/src/markup.rs

//! Tijelo obavještenja: specifikacija dozvoljava <b> <i> <u> <a href> <img>. Pango zna samo
//! b/i/u, pa se ostalo uklanja (tekst linka ostaje), a sve drugo se escape-uje — loš HTML iz
//! nekog programa ne može da pokvari prikaz.

/// Kontrolni znakovi (NUL, ESC…) osim novog reda i taba: Pango/GLib ih ne prima (NUL bi srušio daemon).
pub fn strip_controls(s: &str) -> std::borrow::Cow<'_, str> {
    if s.chars().any(|c| c.is_control() && c != '\n' && c != '\t') {
        s.chars().filter(|&c| !c.is_control() || c == '\n' || c == '\t').collect::<String>().into()
    } else {
        s.into()
    }
}

/// Pango markup od tijela obavještenja.
pub fn to_pango(body: &str) -> String {
    let body = strip_controls(body);
    let body = body.as_ref();
    let mut out = String::with_capacity(body.len() + 16);
    let mut rest = body;
    while let Some(c) = rest.chars().next() {
        match c {
            '<' => {
                let end = rest.find('>').filter(|&e| {
                    let inner = &rest[1..e];
                    !inner.contains('<') && inner.trim_start_matches('/').starts_with(|ch: char| ch.is_ascii_alphabetic())
                });
                if let Some(end) = end {
                    let tag = &rest[1..end];
                    let t = tag.trim().to_ascii_lowercase();
                    let name = t.trim_start_matches('/').split(|ch: char| ch.is_whitespace() || ch == '/').next().unwrap_or("");
                    let closing = t.starts_with('/');
                    let bare = t.trim_start_matches('/').trim_end_matches('/').trim() == name;
                    match name {
                        "b" | "i" | "u" if bare => {
                            out.push('<');
                            if closing { out.push('/'); }
                            out.push_str(name);
                            out.push('>');
                        }
                        "br" => out.push('\n'),
                        "a" | "img" | "span" | "p" | "div" | "font" => {}     // tekst ostaje, oznaka ne
                        _ => {
                            out.push_str("&lt;");
                            rest = &rest[1..];
                            continue;
                        }
                    }
                    rest = &rest[end + 1..];
                    continue;
                }
                out.push_str("&lt;");
            }
            '>' => out.push_str("&gt;"),
            '&' => {
                if let Some(len) = entity_len(rest) {
                    out.push_str(&rest[..len]);
                    rest = &rest[len..];
                    continue;
                }
                out.push_str("&amp;");
            }
            '"' => out.push_str("&quot;"),
            _ => out.push(c),
        }
        rest = &rest[c.len_utf8()..];
    }
    balance(&out)
}

/// Dužina ispravnog entiteta na početku (`&amp;`, `&#233;`, `&#x1F600;`).
fn entity_len(s: &str) -> Option<usize> {
    let end = s.find(';')?;
    if end > 10 { return None; }
    let inner = &s[1..end];
    let ok = matches!(inner, "amp" | "lt" | "gt" | "quot" | "apos")
        || inner.strip_prefix("#x").or_else(|| inner.strip_prefix("#X"))
            .map(|h| !h.is_empty() && u32::from_str_radix(h, 16).ok().and_then(char::from_u32).is_some())
            .unwrap_or(false)
        || inner.strip_prefix('#').map(|d| !d.is_empty() && d.parse::<u32>().ok().and_then(char::from_u32).is_some()).unwrap_or(false);
    ok.then_some(end + 1)
}

/// Zatvori nezatvorene b/i/u i izbaci zatvaranja bez otvaranja (Pango inače odbije cijeli tekst).
fn balance(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    let mut stack: Vec<&str> = Vec::new();
    let mut rest = s;
    while !rest.is_empty() {
        let mut matched = false;
        for tag in ["b", "i", "u"] {
            let open = format!("<{tag}>");
            let close = format!("</{tag}>");
            if rest.starts_with(&open) {
                stack.push(tag);
                out.push_str(&open);
                rest = &rest[open.len()..];
                matched = true;
                break;
            }
            if rest.starts_with(&close) {
                if stack.last() == Some(&tag) {
                    stack.pop();
                    out.push_str(&close);
                } else if stack.contains(&tag) {
                    // pogrešno ugniježđeno: zatvori unutrašnje, pa ovo
                    while let Some(t) = stack.pop() {
                        out.push_str(&format!("</{t}>"));
                        if t == tag { break; }
                    }
                }
                rest = &rest[close.len()..];
                matched = true;
                break;
            }
        }
        if !matched {
            let c = rest.chars().next().unwrap_or(' ');
            out.push(c);
            rest = &rest[c.len_utf8()..];
        }
    }
    while let Some(t) = stack.pop() {
        out.push_str(&format!("</{t}>"));
    }
    out
}

/// Običan tekst (bez oznaka) — rezerva kad markup ipak ne prođe.
pub fn plain(body: &str) -> String {
    let body = strip_controls(body);
    let body = body.as_ref();
    let mut out = String::with_capacity(body.len());
    let mut in_tag = false;
    for c in body.chars() {
        match c {
            '<' => in_tag = true,
            '>' if in_tag => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    out.replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_basic_tags_and_strips_links() {
        assert_eq!(to_pango("<b>Novo</b> od <i>Ane</i>"), "<b>Novo</b> od <i>Ane</i>");
        assert_eq!(to_pango("<a href=\"https://x.rs\">link</a> tu"), "link tu");
        assert_eq!(to_pango("red<br/>drugi"), "red\ndrugi");
        assert_eq!(to_pango("<img src=\"a.png\" alt=\"x\"/>slika"), "slika");
    }

    #[test]
    fn escapes_everything_else() {
        assert_eq!(to_pango("a < b && c > d"), "a &lt; b &amp;&amp; c &gt; d");
        assert_eq!(to_pango("Tom & Jerry &amp; &#233; &#x1F600; &nesto"), "Tom &amp; Jerry &amp; &#233; &#x1F600; &amp;nesto");
        assert_eq!(to_pango("<script>x</script>"), "&lt;script&gt;x&lt;/script&gt;");
        assert_eq!(to_pango("1 <2"), "1 &lt;2");
        assert_eq!(to_pango("<b && c>"), "&lt;b &amp;&amp; c&gt;");
    }

    #[test]
    fn balances_broken_markup() {
        assert_eq!(to_pango("<b>otvoreno"), "<b>otvoreno</b>");
        assert_eq!(to_pango("zatvoreno</b>"), "zatvoreno");
        assert_eq!(to_pango("<b><i>x</b>y</i>"), "<b><i>x</i></b>y");
        for s in ["<b>x", "</i>", "<b><i>x</b>", "a<b", "&#xZZ;", "<u>č</u>"] {
            assert!(pango::parse_markup(&to_pango(s), '\0').is_ok(), "{s}");
        }
    }

    /// Nasumični ulazi (fiksno seme): izlaz mora uvek biti markup koji Pango prihvata, inače bi
    /// tuđe obaveštenje (Discord, e-pošta) pokvarilo karticu.
    #[test]
    fn random_input_is_always_valid_pango() {
        let pieces = ["<b>", "</b>", "<i>", "</i>", "<u>", "</u>", "<a href=\"x\">", "</a>", "<img src=\"y\"/>", "&", "&amp;",
                      "&#169;", "&#xZZ;", "&nbsp;", "<", ">", "\"", "'", "<br>", "<br/>", "\n", "š", "Ћ", "😀", "<b", "</",
                      "<span foreground=\"red\">", "</span>", "<script>", "text", " ", "<<", ">>", "&lt;", "\u{0}", "\u{7f}"];
        let mut seed: u64 = 0x5EED_1234;
        let mut next = || { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; seed };
        for _ in 0..3000 {
            let n = (next() % 14) as usize;
            let input: String = (0..n).map(|_| pieces[(next() % pieces.len() as u64) as usize]).collect();
            let out = to_pango(&input);
            assert!(pango::parse_markup(&out, '\0').is_ok(), "ulaz {input:?} → {out:?}");
            let _ = plain(&input);
        }
    }

    #[test]
    fn plain_text_fallback() {
        assert_eq!(plain("<b>Hej</b> &amp; zdravo"), "Hej & zdravo");
    }
}
