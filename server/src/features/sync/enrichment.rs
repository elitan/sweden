//! Prompt, strict JSON Schema, and output validation for Opper.ai structured document enrichment.

use std::future::Future;
use std::pin::Pin;

use anyhow::bail;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use chrono::NaiveDate;

use crate::db::{DocumentDocType, DocumentEnrichmentFrictionRating, DocumentEnrichmentTopic};

/// Current prompt version key stored in `document_enrichments.prompt_version`.
/// Bump this only when intentionally re-enriching existing documents under a new prompt.
pub const CURRENT_PROMPT_VERSION: &str = "v3";

/// Max characters of document body text sent to the model.
pub const MAX_FULL_TEXT_CHARS: usize = 14_000;

/// Structured Swedish output required from Opper.ai for every enriched document.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EnrichmentOutput {
    /// Neutral, factual Swedish headline (max ~15 words).
    pub headline: String,
    /// Two short neutral Swedish sentences explaining what the proposal means and who is affected.
    pub summary: String,
    /// 1 to 3 concrete, neutral Swedish impacts.
    pub impacts: Vec<String>,
    /// Friction classification where evidence exists (remiss / Lagrådet / betänkande).
    pub friction_rating: Option<DocumentEnrichmentFrictionRating>,
    /// One short factual sentence motivating the friction rating.
    pub friction_rationale: Option<String>,
    /// Plain-language explainer for citizens (problem, proposal, effect, example, who is affected).
    pub explainer: Explainer,
    /// The everyday topic the document is mainly about (for browsing by subject).
    pub topic: DocumentEnrichmentTopic,
    /// When the proposed or decided rules take effect, if the document says so.
    /// Kept as text so one malformed date never discards the whole summary; see [`Self::in_force`].
    pub in_force_date: Option<String>,
}

impl EnrichmentOutput {
    /// The in-force date when the model returned a valid `YYYY-MM-DD` date.
    pub fn in_force(&self) -> Option<NaiveDate> {
        self.in_force_date
            .as_deref()
            .and_then(|s| NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").ok())
    }
}

/// "Förklarat enkelt": always the same five questions, so every proposal reads the same way.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct Explainer {
    /// What is the problem or situation today that the document addresses?
    pub problem: String,
    /// What does the document propose or decide, concretely?
    pub proposal: String,
    /// What is it expected to lead to, according to the document?
    pub expected_effect: String,
    /// A short, concrete everyday example of how it could affect a person or business.
    pub example: String,
    /// Who is mainly affected.
    pub affected: String,
}

/// Input payload sent to Opper.ai `/v3/batches`.
#[derive(Debug, Clone)]
pub struct EnrichmentRequest {
    pub doc_type: DocumentDocType,
    pub canonical_code: Option<String>,
    pub title: String,
    pub status_text: Option<String>,
    pub summary_excerpt: Option<String>,
    /// Body text of the document (truncated), when it could be fetched from the source.
    pub full_text: Option<String>,
}

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

pub(crate) fn strict_output_schema() -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": [
            "headline",
            "summary",
            "impacts",
            "friction_rating",
            "friction_rationale",
            "explainer",
            "topic",
            "in_force_date"
        ],
        "properties": {
            "headline": {
                "type": "string",
                "description": "Enkel och saklig svensk rubrik som säger vad som ändras, max 12 ord. Undvik byråkratord som 'kompletterande bestämmelser'."
            },
            "summary": {
                "type": "string",
                "description": "I korthet: en eller två enkla meningar som en 15-åring förstår, om vad dokumentet går ut på."
            },
            "impacts": {
                "type": "array",
                "minItems": 1,
                "maxItems": 3,
                "items": { "type": "string" },
                "description": "1 till 3 konkreta, neutrala effekter på svenska."
            },
            "friction_rating": {
                "anyOf": [
                    { "type": "string", "enum": ["approved", "remarks", "rejected", "neutral"] },
                    { "type": "null" }
                ],
                "description": "Friktionsklassificering när underlag finns (t.ex. remiss, Lagrådet eller utskottsbetänkande), annars null."
            },
            "friction_rationale": {
                "anyOf": [{ "type": "string" }, { "type": "null" }],
                "description": "En kort saklig motivering på svenska om friction_rating är satt, annars null."
            },
            "topic": {
                "type": "string",
                "enum": ["vard", "skola", "brott", "ekonomi", "arbete", "migration", "miljo", "forsvar", "boende", "familj", "demokrati", "omvarld"],
                "description": "Det vardagsämne dokumentet främst handlar om: vard = vård, omsorg, hälsa, apotek; skola = förskola, skola, högskola, forskning; brott = brott, polis, domstolar, trygghet; ekonomi = skatter, statsbudget, finansmarknad, bank; arbete = jobb, arbetsmarknad, företag, näringsliv; migration = migration, medborgarskap, integration; miljo = klimat, miljö, energi, jordbruk, djur; forsvar = försvar, krisberedskap, säkerhet; boende = bostäder, byggande, trafik, infrastruktur, post; familj = familj, barn, pension, socialförsäkring, sjukpenning; demokrati = val, grundlag, myndigheter, kultur, medier, idrott, digitalisering; omvarld = EU, utrikes, bistånd, handel med omvärlden."
            },
            "in_force_date": {
                "anyOf": [{ "type": "string" }, { "type": "null" }],
                "description": "Datum (ÅÅÅÅ-MM-DD) då de nya reglerna föreslås träda i kraft eller börjar gälla, endast om dokumentet uttryckligen anger det (t.ex. 'den 1 juli 2027'). Annars null."
            },
            "explainer": {
                "type": "object",
                "additionalProperties": false,
                "required": ["problem", "proposal", "expected_effect", "example", "affected"],
                "properties": {
                    "problem": {
                        "type": "string",
                        "description": "Problemet idag: 1–2 enkla meningar om vilket problem eller vilken situation dokumentet utgår från, så som dokumentet beskriver det."
                    },
                    "proposal": {
                        "type": "string",
                        "description": "Vad förslaget innebär: 1–2 enkla meningar om vad som konkret föreslås eller beslutas."
                    },
                    "expected_effect": {
                        "type": "string",
                        "description": "Vad det väntas leda till: 1–2 meningar om den effekt dokumentet själv säger att förslaget ska få."
                    },
                    "example": {
                        "type": "string",
                        "description": "Ett konkret vardagsexempel (1–2 meningar) som visar hur förslaget kan påverka en person, familj, företag eller kommun. Ska följa av underlaget; hitta inte på siffror."
                    },
                    "affected": {
                        "type": "string",
                        "description": "Vilka som främst berörs, kort uppräkning (t.ex. 'Föräldrar med barn i förskolan, kommuner')."
                    }
                }
            }
        }
    })
}

/// Build the neutral Swedish system + user messages for Opper.ai `/v3/batches`.
pub(crate) fn build_messages(req: &EnrichmentRequest) -> Value {
    let system_prompt = "Du förklarar svenska regerings- och riksdagsdokument för vanliga medborgare. \
        Skriv på enkel, konkret svenska som en 15-åring förstår: korta meningar, vardagsord, inga förkortningar \
        utan förklaring, inga byråkratiska uttryck. Var strikt neutral och saklig – inga åsikter eller värdeord. \
        Håll dig till underlaget. Beskriv problem och väntad effekt så som dokumentet självt beskriver dem \
        (t.ex. 'Enligt regeringen …'). Exemplet ska vara konkret och vardagligt och följa direkt av förslaget; \
        hitta inte på siffror eller fakta. Om underlaget är tunt: skriv det du säkert kan säga och var försiktig. \
        Välj det ämne en vanlig person skulle leta under. Ange in_force_date bara om datumet står i texten. \
        Sätt friction_rating endast när underlaget innehåller remiss-, lagråds- eller utskottsbedömning; annars null.";

    let doc_type_label = doc_type_swedish_label(req.doc_type);
    let body = match req.full_text.as_deref() {
        Some(text) if !text.trim().is_empty() => truncate_chars(text, MAX_FULL_TEXT_CHARS),
        _ => req.summary_excerpt.clone().unwrap_or_else(|| {
            "Ingen dokumenttext tillgänglig; utgå försiktigt från titel och dokumenttyp."
                .to_string()
        }),
    };
    let user_prompt = format!(
        "Dokumenttyp: {doc_type_label}\nBeteckning: {}\nTitel: {}\nStatus: {}\n\nDokumenttext (kan vara avkortad):\n{}",
        req.canonical_code.as_deref().unwrap_or("Saknas"),
        req.title,
        req.status_text.as_deref().unwrap_or("Ej angiven"),
        body
    );

    json!([
        { "role": "system", "content": system_prompt },
        { "role": "user", "content": user_prompt }
    ])
}

/// Truncate to at most `max` characters on a char boundary.
pub fn truncate_chars(text: &str, max: usize) -> String {
    match text.char_indices().nth(max) {
        Some((idx, _)) => format!("{}…", &text[..idx]),
        None => text.to_string(),
    }
}

/// Build the strict `response_format` JSON schema envelope for Opper.ai `/v3/batches`.
pub(crate) fn response_format() -> Value {
    json!({
        "type": "json_schema",
        "json_schema": {
            "name": "swedish_gov_document_enrichment",
            "strict": true,
            "schema": strict_output_schema()
        }
    })
}

pub fn validate_enrichment_output(out: &EnrichmentOutput) -> anyhow::Result<()> {
    if out.headline.trim().is_empty() {
        bail!("enrichment headline must not be empty");
    }
    if out.summary.trim().is_empty() {
        bail!("enrichment summary must not be empty");
    }
    if out.impacts.is_empty() || out.impacts.len() > 3 {
        bail!(
            "enrichment impacts must contain 1-3 items, got {}",
            out.impacts.len()
        );
    }
    let e = &out.explainer;
    for (name, value) in [
        ("problem", &e.problem),
        ("proposal", &e.proposal),
        ("expected_effect", &e.expected_effect),
        ("example", &e.example),
        ("affected", &e.affected),
    ] {
        if value.trim().is_empty() {
            bail!("enrichment explainer.{name} must not be empty");
        }
    }
    Ok(())
}

fn doc_type_swedish_label(dt: DocumentDocType) -> &'static str {
    match dt {
        DocumentDocType::Dir => "Kommittédirektiv (Dir.)",
        DocumentDocType::Sou => "Statens offentliga utredningar (SOU)",
        DocumentDocType::Ds => "Departementsserien (Ds)",
        DocumentDocType::Remiss => "Remiss",
        DocumentDocType::Lagradsremiss => "Lagrådsremiss",
        DocumentDocType::Prop => "Proposition (Prop.)",
        DocumentDocType::Bet => "Utskottsbetänkande (Bet.)",
        DocumentDocType::Sfs => "Svensk författningssamling (SFS)",
        DocumentDocType::Ip => "Interpellation",
        DocumentDocType::Fr => "Skriftlig fråga",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_strict_enrichment_schema_rules() {
        let valid = EnrichmentOutput {
            headline: "Nya regler för civila vapentransporter".into(),
            summary:
                "Förslaget skärper säkerhetskraven. Transportörer och tillsynsmyndigheter berörs."
                    .into(),
            impacts: vec!["Tydligare tillståndskrav".into()],
            friction_rating: Some(DocumentEnrichmentFrictionRating::Neutral),
            friction_rationale: Some("Ingen formell avvikelse noterad i underlaget.".into()),
            topic: DocumentEnrichmentTopic::Brott,
            in_force_date: Some("2027-07-01".into()),
            explainer: Explainer {
                problem: "Enligt regeringen är reglerna för transporter otydliga.".into(),
                proposal: "Transporter av vapen ska kräva tillstånd.".into(),
                expected_effect: "Färre vapen ska försvinna under transport.".into(),
                example: "Ett åkeri som kör jaktvapen måste först söka tillstånd.".into(),
                affected: "Åkerier, vapenhandlare, Polisen".into(),
            },
        };
        assert!(validate_enrichment_output(&valid).is_ok());
        assert_eq!(valid.in_force(), NaiveDate::from_ymd_opt(2027, 7, 1));
        let mut bad_date = valid.clone();
        bad_date.in_force_date = Some("1 juli 2027".into());
        assert_eq!(bad_date.in_force(), None);

        let mut empty_example = valid.clone();
        empty_example.explainer.example = " ".into();
        assert!(validate_enrichment_output(&empty_example).is_err());

        assert_eq!(truncate_chars("åäö", 2), "åä…");
        assert_eq!(truncate_chars("ab", 5), "ab");

        let mut empty_impacts = valid.clone();
        empty_impacts.impacts = vec![];
        assert!(validate_enrichment_output(&empty_impacts).is_err());

        let mut too_many_impacts = valid.clone();
        too_many_impacts.impacts = vec!["a".into(), "b".into(), "c".into(), "d".into()];
        assert!(validate_enrichment_output(&too_many_impacts).is_err());

        let mut empty_headline = valid;
        empty_headline.headline = "   ".into();
        assert!(validate_enrichment_output(&empty_headline).is_err());
    }
}
