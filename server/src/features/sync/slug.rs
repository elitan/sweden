//! Swedish-aware slug generation and ministry code normalization.

/// Convert a Swedish string into a clean URL slug (`å/ä -> a`, `ö -> o`, `é -> e`).
pub fn slugify(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut prev_dash = true;
    for ch in input.chars() {
        let mapped = match ch {
            'å' | 'Å' | 'ä' | 'Ä' | 'á' | 'Á' | 'à' | 'À' => Some('a'),
            'ö' | 'Ö' | 'ó' | 'Ó' | 'ø' | 'Ø' => Some('o'),
            'é' | 'É' | 'è' | 'È' | 'ê' | 'Ê' => Some('e'),
            'ü' | 'Ü' | 'ú' | 'Ú' => Some('u'),
            'í' | 'Í' => Some('i'),
            'ç' | 'Ç' => Some('c'),
            'ñ' | 'Ñ' => Some('n'),
            c if c.is_ascii_alphanumeric() => Some(c.to_ascii_lowercase()),
            _ => None,
        };
        if let Some(c) = mapped {
            out.push(c);
            prev_dash = false;
        } else if !prev_dash {
            out.push('-');
            prev_dash = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    if out.len() > 80 {
        let mut truncated: String = out.chars().take(80).collect();
        while truncated.ends_with('-') {
            truncated.pop();
        }
        truncated
    } else if out.is_empty() {
        "item".to_string()
    } else {
        out
    }
}

/// Canonical Swedish government ministry metadata.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CanonicalDepartment {
    pub code: &'static str,
    pub slug: &'static str,
    pub name: &'static str,
    pub is_prime_ministers_office: bool,
    pub is_active: bool,
    pub source_url: &'static str,
}

/// All active Swedish ministries (plus Prime Minister's Office) and key historical predecessors
/// so historical documents and tenures stay linked across cabinet reorganizations.
pub const KNOWN_DEPARTMENTS: &[CanonicalDepartment] = &[
    CanonicalDepartment {
        code: "SB",
        slug: "statsradsberedningen",
        name: "Statsrådsberedningen",
        is_prime_ministers_office: true,
        is_active: true,
        source_url: "https://www.regeringen.se/sveriges-regering/statsradsberedningen/",
    },
    CanonicalDepartment {
        code: "A",
        slug: "arbetsmarknadsdepartementet",
        name: "Arbetsmarknadsdepartementet",
        is_prime_ministers_office: false,
        is_active: true,
        source_url: "https://www.regeringen.se/sveriges-regering/arbetsmarknadsdepartementet/",
    },
    CanonicalDepartment {
        code: "Fi",
        slug: "finansdepartementet",
        name: "Finansdepartementet",
        is_prime_ministers_office: false,
        is_active: true,
        source_url: "https://www.regeringen.se/sveriges-regering/finansdepartementet/",
    },
    CanonicalDepartment {
        code: "Fö",
        slug: "forsvarsdepartementet",
        name: "Försvarsdepartementet",
        is_prime_ministers_office: false,
        is_active: true,
        source_url: "https://www.regeringen.se/sveriges-regering/forsvarsdepartementet/",
    },
    CanonicalDepartment {
        code: "Ju",
        slug: "justitiedepartementet",
        name: "Justitiedepartementet",
        is_prime_ministers_office: false,
        is_active: true,
        source_url: "https://www.regeringen.se/sveriges-regering/justitiedepartementet/",
    },
    CanonicalDepartment {
        code: "KN",
        slug: "klimat-och-naringslivsdepartementet",
        name: "Klimat- och näringslivsdepartementet",
        is_prime_ministers_office: false,
        is_active: true,
        source_url: "https://www.regeringen.se/sveriges-regering/klimat--och-naringslivsdepartementet/",
    },
    CanonicalDepartment {
        code: "Ku",
        slug: "kulturdepartementet",
        name: "Kulturdepartementet",
        is_prime_ministers_office: false,
        is_active: true,
        source_url: "https://www.regeringen.se/sveriges-regering/kulturdepartementet/",
    },
    CanonicalDepartment {
        code: "LI",
        slug: "landsbygds-och-infrastrukturdepartementet",
        name: "Landsbygds- och infrastrukturdepartementet",
        is_prime_ministers_office: false,
        is_active: true,
        source_url: "https://www.regeringen.se/sveriges-regering/landsbygds--och-infrastrukturdepartementet/",
    },
    CanonicalDepartment {
        code: "S",
        slug: "socialdepartementet",
        name: "Socialdepartementet",
        is_prime_ministers_office: false,
        is_active: true,
        source_url: "https://www.regeringen.se/sveriges-regering/socialdepartementet/",
    },
    CanonicalDepartment {
        code: "U",
        slug: "utbildningsdepartementet",
        name: "Utbildningsdepartementet",
        is_prime_ministers_office: false,
        is_active: true,
        source_url: "https://www.regeringen.se/sveriges-regering/utbildningsdepartementet/",
    },
    CanonicalDepartment {
        code: "UD",
        slug: "utrikesdepartementet",
        name: "Utrikesdepartementet",
        is_prime_ministers_office: false,
        is_active: true,
        source_url: "https://www.regeringen.se/sveriges-regering/utrikesdepartementet/",
    },
    // Historical ministries (reorganized in 2023)
    CanonicalDepartment {
        code: "I",
        slug: "infrastrukturdepartementet",
        name: "Infrastrukturdepartementet",
        is_prime_ministers_office: false,
        is_active: false,
        source_url: "https://www.regeringen.se/sveriges-regering/",
    },
    CanonicalDepartment {
        code: "M",
        slug: "miljodepartementet",
        name: "Miljödepartementet",
        is_prime_ministers_office: false,
        is_active: false,
        source_url: "https://www.regeringen.se/sveriges-regering/",
    },
    CanonicalDepartment {
        code: "N",
        slug: "naringsdepartementet",
        name: "Näringsdepartementet",
        is_prime_ministers_office: false,
        is_active: false,
        source_url: "https://www.regeringen.se/sveriges-regering/",
    },
];

/// Normalize department names, abbreviations (e.g. `Ju-dep`, `Fi`, `Justitiedepartementet`),
/// g0v sender codes, or parliamentary committee codes to a canonical department code.
pub fn normalize_department_code(raw: &str) -> Option<&'static str> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }

    // Direct code match (case-insensitive)
    let lower = trimmed.to_lowercase();
    match lower.as_str() {
        "sb" | "sb-dep" | "1293" | "statsrådsberedningen" => return Some("SB"),
        "a" | "a-dep" | "1284" | "arbetsmarknadsdepartementet" => return Some("A"),
        "fi" | "fi-dep" | "1285" | "finansdepartementet" => return Some("Fi"),
        "fö" | "fo" | "fö-dep" | "fo-dep" | "1286" | "försvarsdepartementet" => {
            return Some("Fö");
        }
        "ju" | "ju-dep" | "1287" | "justitiedepartementet" => return Some("Ju"),
        "kn" | "kn-dep" | "1291" | "klimat- och näringslivsdepartementet" => return Some("KN"),
        "ku" | "ku-dep" | "1288" | "kulturdepartementet" => return Some("Ku"),
        "li"
        | "li-dep"
        | "2425"
        | "landsbygds- och infrastrukturdepartementet"
        | "jordbruks-, landsbygds- och infrastrukturdepartementet" => return Some("LI"),
        "s" | "s-dep" | "1292" | "socialdepartementet" => return Some("S"),
        "u" | "u-dep" | "1294" | "utbildningsdepartementet" => return Some("U"),
        "ud" | "ud-dep" | "1295" | "utrikesdepartementet" => return Some("UD"),
        "i" | "i-dep" | "infrastrukturdepartementet" => return Some("I"),
        "m" | "m-dep" | "miljödepartementet" => return Some("M"),
        "n" | "n-dep" | "näringsdepartementet" => return Some("N"),
        _ => {}
    }

    // Substring fallbacks for slightly variant official strings
    if lower.contains("statsrådsberedning") {
        Some("SB")
    } else if lower.contains("arbetsmarknadsdep") {
        Some("A")
    } else if lower.contains("finansdep") {
        Some("Fi")
    } else if lower.contains("försvarsdep") {
        Some("Fö")
    } else if lower.contains("justitiedep") {
        Some("Ju")
    } else if lower.contains("klimat") && lower.contains("närings") {
        Some("KN")
    } else if lower.contains("kulturdep") {
        Some("Ku")
    } else if lower.contains("landsbygds")
        || lower.contains("infrastrukturdep") && lower.contains("landsbygd")
    {
        Some("LI")
    } else if lower.contains("socialdep") {
        Some("S")
    } else if lower.contains("utbildningsdep") {
        Some("U")
    } else if lower.contains("utrikesdep") {
        Some("UD")
    } else {
        None
    }
}

/// Best-effort fallback mapping from a Riksdag parliamentary committee code (`organ`)
/// to its primary counterpart ministry when a committee report has no direct prop department.
pub fn department_code_from_committee(committee: &str) -> Option<&'static str> {
    match committee.trim() {
        "AU" => Some("A"),
        "FiU" | "SkU" => Some("Fi"),
        "FöU" => Some("Fö"),
        "JuU" | "CU" | "KU" => Some("Ju"),
        "MJU" | "NU" => Some("KN"),
        "KrU" => Some("Ku"),
        "TU" => Some("LI"),
        "SoU" | "SfU" => Some("S"),
        "UbU" => Some("U"),
        "UU" => Some("UD"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugifies_swedish_diacritics() {
        assert_eq!(slugify("Åsa-Lotta Örbrink"), "asa-lotta-orbrink");
        assert_eq!(
            slugify("Klimat- och näringslivsdepartementet"),
            "klimat-och-naringslivsdepartementet"
        );
        assert_eq!(slugify("Prop. 2026/27:29"), "prop-2026-27-29");
    }

    #[test]
    fn normalizes_department_variants() {
        assert_eq!(normalize_department_code("Ju-dep"), Some("Ju"));
        assert_eq!(normalize_department_code("1285"), Some("Fi"));
        assert_eq!(
            normalize_department_code("Jordbruks-, landsbygds- och infrastrukturdepartementet"),
            Some("LI")
        );
        assert_eq!(
            normalize_department_code("Försvarsdepartementet"),
            Some("Fö")
        );
        assert_eq!(normalize_department_code("Regeringen"), None);
    }
}
