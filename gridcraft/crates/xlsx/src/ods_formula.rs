//! OpenFormula (ODF 1.3 Part 4) as LibreOffice writes it in `table:formula`, to and from the
//! A1 text the model keeps: `of:=SUM([.A1:.B2];[Other.C3])` is `SUM(A1:B2,Other!C3)`.

/// Longest formula text either direction handles; longer text is left as it is.
const MAX_LEN: usize = 64 * 1024;

/// `of:=…` (or a formula without a namespace) → model text without the leading `=`. `None` when
/// the formula uses another namespace or cannot be translated.
pub(crate) fn from_ods(formula: &str) -> Option<String> {
    let body = match formula.split_once(':') {
        Some((ns, rest)) if ns.eq_ignore_ascii_case("of") => rest,
        Some((ns, _)) if ns.chars().all(|c| c.is_ascii_alphabetic()) && ns.len() > 1 && !ns.eq_ignore_ascii_case("of") => {
            // `msoxl:` and other namespaces: not OpenFormula.
            if formula.starts_with('=') {
                formula
            } else {
                return None;
            }
        }
        _ => formula,
    };
    if body.len() > MAX_LEN {
        return None;
    }
    let body = body.trim_start().strip_prefix('=').unwrap_or(body);
    let chars: Vec<char> = body.chars().collect();
    let mut out = String::with_capacity(body.len());
    let mut i = 0;
    let mut braces = 0u32;
    while let Some(&c) = chars.get(i) {
        match c {
            '"' => i = copy_string(&chars, i, &mut out),
            '[' => {
                let end = chars.iter().skip(i).position(|&x| x == ']').map(|p| p + i)?;
                let inner: String = chars.get(i + 1..end)?.iter().collect();
                out.push_str(&ods_ref(&inner)?);
                i = end + 1;
            }
            '{' => {
                braces += 1;
                out.push('{');
                i += 1;
            }
            '}' => {
                braces = braces.saturating_sub(1);
                out.push('}');
                i += 1;
            }
            ';' => {
                out.push(',');
                i += 1;
            }
            '|' if braces > 0 => {
                out.push(';');
                i += 1;
            }
            '~' => {
                out.push(',');
                i += 1;
            }
            _ => {
                out.push(c);
                i += 1;
            }
        }
    }
    Some(out)
}

/// Copies a `"…"` string literal (with `""` escapes) from `start`; returns the index after it.
fn copy_string(chars: &[char], start: usize, out: &mut String) -> usize {
    out.push('"');
    let mut i = start + 1;
    while let Some(&c) = chars.get(i) {
        out.push(c);
        i += 1;
        if c == '"' {
            if chars.get(i) == Some(&'"') {
                out.push('"');
                i += 1;
            } else {
                return i;
            }
        }
    }
    i
}

/// `.A1`, `.A1:.B2`, `Sheet.A1`, `$'My sheet'.$A$1:.$B$2`, `.A:.A` → A1 text.
fn ods_ref(inner: &str) -> Option<String> {
    if inner.contains("#REF!") {
        return Some("#REF!".into());
    }
    let parts = split_outside_quotes(inner, ':');
    let mut sheet: Option<String> = None;
    let mut cells = Vec::new();
    for (k, part) in parts.iter().enumerate() {
        let part = part.trim();
        let (sh, cell) = split_sheet(part)?;
        if k == 0 {
            sheet = sh;
        }
        cells.push(cell.to_string());
    }
    let mut out = String::new();
    if let Some(sh) = sheet {
        out.push_str(&sheet_prefix(&sh));
    }
    out.push_str(&cells.join(":"));
    Some(out)
}

/// `Sheet.A1` → (Some("Sheet"), "A1"); `.A1` → (None, "A1").
fn split_sheet(part: &str) -> Option<(Option<String>, &str)> {
    let part = part.strip_prefix('$').unwrap_or(part);
    if let Some(rest) = part.strip_prefix('\'') {
        let mut name = String::new();
        let mut chars = rest.char_indices().peekable();
        while let Some((i, c)) = chars.next() {
            if c == '\'' {
                if chars.peek().map(|(_, n)| *n) == Some('\'') {
                    name.push('\'');
                    chars.next();
                    continue;
                }
                let after = rest.get(i + 1..)?;
                let cell = after.strip_prefix('.')?;
                return Some((Some(name), cell));
            }
            name.push(c);
        }
        return None;
    }
    match part.rfind('.') {
        Some(0) => Some((None, part.get(1..)?)),
        Some(p) => Some((Some(part.get(..p)?.to_string()), part.get(p + 1..)?)),
        None => Some((None, part)),
    }
}

fn split_outside_quotes(s: &str, sep: char) -> Vec<String> {
    let mut parts = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    for c in s.chars() {
        if c == '\'' {
            quoted = !quoted;
        }
        if c == sep && !quoted {
            parts.push(std::mem::take(&mut cur));
        } else {
            cur.push(c);
        }
    }
    parts.push(cur);
    parts
}

fn sheet_prefix(name: &str) -> String {
    let plain = !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_') && !name.starts_with(|c: char| c.is_ascii_digit());
    if plain { format!("{name}!") } else { format!("'{}'!", name.replace('\'', "''")) }
}

/// Model text (without `=`) → `of:=…`.
pub(crate) fn to_ods(text: &str) -> String {
    let body = text.strip_prefix('=').unwrap_or(text);
    if body.len() > MAX_LEN {
        return format!("of:={body}");
    }
    let chars: Vec<char> = body.chars().collect();
    let mut out = String::from("of:=");
    let mut i = 0;
    let mut braces = 0u32;
    while let Some(&c) = chars.get(i) {
        match c {
            '"' => i = copy_string(&chars, i, &mut out),
            '{' => {
                braces += 1;
                out.push('{');
                i += 1;
            }
            '}' => {
                braces = braces.saturating_sub(1);
                out.push('}');
                i += 1;
            }
            ',' => {
                out.push(';');
                i += 1;
            }
            ';' if braces > 0 => {
                out.push('|');
                i += 1;
            }
            '\'' => {
                // A quoted sheet name: 'My sheet'!A1.
                let mut j = i + 1;
                while let Some(&q) = chars.get(j) {
                    if q == '\'' {
                        if chars.get(j + 1) == Some(&'\'') {
                            j += 2;
                            continue;
                        }
                        break;
                    }
                    j += 1;
                }
                if chars.get(j + 1) == Some(&'!') {
                    let sheet: String = chars.get(i + 1..j).map(|s| s.iter().collect()).unwrap_or_default();
                    let (refs, end) = take_ref(&chars, j + 2);
                    if let Some(r) = refs.as_deref().and_then(|r| a1_to_ods(Some(&sheet.replace("''", "'")), r)) {
                        out.push_str(&r);
                        i = end;
                        continue;
                    }
                }
                let lit: String = chars.get(i..=j.min(chars.len().saturating_sub(1))).map(|s| s.iter().collect()).unwrap_or_default();
                out.push_str(&lit);
                i = j + 1;
            }
            c if c.is_alphabetic() || c == '$' || c == '_' => {
                let start = i;
                let mut j = i;
                while let Some(&x) = chars.get(j) {
                    if x.is_alphanumeric() || matches!(x, '$' | '_' | '.' | '!' | ':') {
                        j += 1;
                    } else {
                        break;
                    }
                }
                let word: String = chars.get(start..j).map(|s| s.iter().collect()).unwrap_or_default();
                let call = chars.get(j) == Some(&'(');
                let prev_word = start > 0 && chars.get(start - 1).is_some_and(|p| p.is_alphanumeric());
                let converted = if call || prev_word {
                    None
                } else {
                    match word.rsplit_once('!') {
                        Some((sheet, r)) => a1_to_ods(Some(sheet), r),
                        None => a1_to_ods(None, &word),
                    }
                };
                out.push_str(converted.as_deref().unwrap_or(&word));
                i = j;
            }
            _ => {
                out.push(c);
                i += 1;
            }
        }
    }
    out
}

/// The reference run starting at `start` (letters, digits, `$`, `:`).
fn take_ref(chars: &[char], start: usize) -> (Option<String>, usize) {
    let mut j = start;
    while let Some(&x) = chars.get(j) {
        if x.is_ascii_alphanumeric() || x == '$' || x == ':' {
            j += 1;
        } else {
            break;
        }
    }
    (chars.get(start..j).map(|s| s.iter().collect()), j)
}

/// `A1`, `$A$1:B2`, `A:A`, `1:3` (with an optional sheet) → `[Sheet.A1:.B2]`; `None` when `r`
/// is not a reference (a name, TRUE…).
fn a1_to_ods(sheet: Option<&str>, r: &str) -> Option<String> {
    let parts: Vec<&str> = r.split(':').collect();
    if parts.is_empty() || parts.len() > 2 {
        return None;
    }
    let whole = parts.len() == 2;
    for p in &parts {
        if !is_ref_part(p, whole) {
            return None;
        }
    }
    let sheet = match sheet {
        Some(s) => {
            let plain = s.chars().all(|c| c.is_alphanumeric() || c == '_');
            if plain { s.to_string() } else { format!("'{}'", s.replace('\'', "''")) }
        }
        None => String::new(),
    };
    let mut out = format!("[{sheet}.{}", parts.first()?);
    if let Some(second) = parts.get(1) {
        out.push_str(&format!(":.{second}"));
    }
    out.push(']');
    Some(out)
}

/// A cell (`$A$1`), or with `range` also a whole column (`A`) or row (`3`).
fn is_ref_part(p: &str, range: bool) -> bool {
    let s = p.strip_prefix('$').unwrap_or(p);
    let letters = s.chars().take_while(char::is_ascii_alphabetic).count();
    let rest = s.get(letters..).unwrap_or("");
    let rest = rest.strip_prefix('$').unwrap_or(rest);
    let digits_ok = !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit()) && !rest.starts_with('0');
    match (letters, rest.is_empty()) {
        (1..=3, false) => digits_ok && s.get(..letters).is_some_and(col_ok),
        (1..=3, true) => range && s.get(..letters).is_some_and(col_ok) && !s.ends_with('$'),
        (0, false) => range && digits_ok,
        _ => false,
    }
}

fn col_ok(letters: &str) -> bool {
    let n = letters.chars().fold(0u32, |n, c| n * 26 + (c.to_ascii_uppercase() as u32 - 'A' as u32 + 1));
    n <= 16_384
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn openformula_reads_as_a1() {
        assert_eq!(from_ods("of:=SUM([.A1:.A3])").as_deref(), Some("SUM(A1:A3)"));
        assert_eq!(from_ods("of:=IF([.B2]>0;\"ja;nein\";[Tabelle2.$C$3])").as_deref(), Some("IF(B2>0,\"ja;nein\",Tabelle2!$C$3)"));
        assert_eq!(from_ods("of:=['Mein Blatt'.A1]*2").as_deref(), Some("'Mein Blatt'!A1*2"));
        assert_eq!(from_ods("of:=SUM({1;2|3;4})").as_deref(), Some("SUM({1,2;3,4})"));
        assert_eq!(from_ods("of:=[.A:.A]").as_deref(), Some("A:A"));
        assert_eq!(from_ods("msoxl:=A1"), None);
    }

    #[test]
    fn a1_writes_as_openformula() {
        assert_eq!(to_ods("SUM(A1:A3)"), "of:=SUM([.A1:.A3])");
        assert_eq!(to_ods("IF(B2>0,\"ja,nein\",Tabelle2!$C$3)"), "of:=IF([.B2]>0;\"ja,nein\";[Tabelle2.$C$3])");
        assert_eq!(to_ods("'Mein Blatt'!A1*2"), "of:=['Mein Blatt'.A1]*2");
        assert_eq!(to_ods("LOG10(A1)+TRUE"), "of:=LOG10([.A1])+TRUE");
        assert_eq!(to_ods("SUM({1,2;3,4})"), "of:=SUM({1;2|3;4})");
        assert_eq!(to_ods("Umsatz*2"), "of:=Umsatz*2");
    }

    #[test]
    fn round_trip() {
        for f in ["SUM(A1:B9)/COUNT(Tabelle1!A:A)", "VLOOKUP(\"x\",'a b'!$A$1:$C$9,3,FALSE)", "A1&\"[x]\""] {
            assert_eq!(from_ods(&to_ods(f)).as_deref(), Some(f), "{f}");
        }
    }

    #[test]
    fn hostile_text_does_not_panic() {
        for s in ["of:=[", "of:=['", "of:=[.'x", "of:=\"", "'", "'a'!", "$", "of:=[a.b.c:]", "ÄÖ:Ü", "of:=[.A1:.B2:.C3]"] {
            let _ = from_ods(s);
            let _ = to_ods(s);
        }
    }
}
