//! Spisak jezika iz `po/LINGUAS` → `$OUT_DIR/catalogs.rs`: (oznaka, naziv na tom jeziku, ceo .po ugrađen u binarku).
//! Naziv je `X-Language-Name` iz zaglavlja kataloga. Novi jezik = novi .po + red u LINGUAS, bez izmene koda.
use std::path::PathBuf;

fn header_field(po: &str, key: &str) -> Option<String> {
    // zaglavlje je prvi unos (msgid ""), polja su redovi "Key: vrednost\n"
    let prefix = format!("\"{key}:");
    po.lines().take_while(|l| !l.trim().is_empty()).find_map(|l| {
        let l = l.trim();
        l.strip_prefix(&prefix).map(|r| r.trim_end_matches('"').trim_end_matches("\\n").trim().to_string())
    })
}

fn main() {
    let po_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("../../po");
    let po_dir = po_dir.canonicalize().expect("po/ folder");
    let linguas = po_dir.join("LINGUAS");
    println!("cargo:rerun-if-changed={}", linguas.display());
    let list = std::fs::read_to_string(&linguas).expect("po/LINGUAS");
    let mut langs = vec![("en".to_string(), "English".to_string(), None)];
    for code in list.lines().map(|l| l.split('#').next().unwrap_or("").trim()).filter(|l| !l.is_empty()) {
        for code in code.split_whitespace() {
            let path = po_dir.join(format!("{code}.po"));
            println!("cargo:rerun-if-changed={}", path.display());
            let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            let name = header_field(&text, "X-Language-Name").unwrap_or_else(|| code.to_string());
            assert!(header_field(&text, "Plural-Forms").is_some(), "{code}.po: nema Plural-Forms");
            langs.push((code.to_string(), name, Some(path)));
        }
    }
    let mut out = String::from("/// Podržani jezici (oznaka, naziv na tom jeziku) — iz po/LINGUAS; engleski je prvi\n");
    out += "pub const LANGUAGES: &[(&str, &str)] = &[\n";
    for (code, name, _) in &langs {
        out += &format!("    ({code:?}, {name:?}),\n");
    }
    out += "];\n\nstatic CATALOGS: &[(&str, &str)] = &[\n";
    for (code, _, path) in &langs {
        if let Some(p) = path {
            out += &format!("    ({code:?}, include_str!({:?})),\n", p.display().to_string());
        }
    }
    out += "];\n";
    std::fs::write(PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("catalogs.rs"), out).unwrap();
}
