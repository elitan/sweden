//! Prompt, strict JSON Schema, and output validation for Opper.ai structured document enrichment.

use std::future::Future;
use std::pin::Pin;

use anyhow::bail;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use chrono::NaiveDate;

use crate::db::{DocumentDocType, DocumentEnrichmentFrictionRating, DocumentEnrichmentTopic};
use ts_rs::TS;

/// Current prompt version key stored in `document_enrichments.prompt_version`.
/// Bump this only when intentionally re-enriching existing documents under a new prompt.
pub const CURRENT_PROMPT_VERSION: &str = "v4";

/// Canonical audience groups ("Vem påverkas") for structured filtering and badges.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum AffectedGroup {
    Medborgare,
    BarnFamilj,
    Pensionarer,
    Studerande,
    Foretag,
    Kommuner,
    Regioner,
    Myndigheter,
    UtlandskaMedborgare,
    Civilsamhalle,
}

/// Deterministic fallback that derives canonical affected groups from free-text `explainer.affected`
/// (used for v2/v3 enrichments that predate structured `affected_groups`).
pub fn derive_affected_groups_from_text(text: &str) -> Vec<AffectedGroup> {
    let lower = text.to_lowercase();
    let mut out = Vec::new();
    let rules: &[(&[&str], AffectedGroup)] = &[
        (
            &[
                "privatperson",
                "medborgare",
                "hushåll",
                "konsument",
                "invånare",
                "allmänhet",
                "bilägare",
                "skattebetalare",
                "boende",
                "hyresgäst",
                "patient",
                "arbetstagare",
                "löntagare",
            ],
            AffectedGroup::Medborgare,
        ),
        (
            &[
                "barn",
                "föräld",
                "familj",
                "ungdom",
                "förskol",
                "vårdnadshav",
            ],
            AffectedGroup::BarnFamilj,
        ),
        (
            &["pensionär", "äldre", "äldreomsorg", "ålderspension"],
            AffectedGroup::Pensionarer,
        ),
        (
            &[
                "elev",
                "student",
                "studerande",
                "skol",
                "universitet",
                "högskol",
                "forskare",
            ],
            AffectedGroup::Studerande,
        ),
        (
            &[
                "företag",
                "näringsliv",
                "arbetsgivare",
                "bank",
                "bolag",
                "bransch",
                "handlare",
                "åkeri",
                "lantbruk",
                "jordbruk",
                "producent",
                "operatör",
                "leverantör",
                "verksamhetsutövare",
            ],
            AffectedGroup::Foretag,
        ),
        (&["kommun", "socialtjänst"], AffectedGroup::Kommuner),
        (
            &["region", "sjukvård", "hälso- och sjukvård", "vårdgivare"],
            AffectedGroup::Regioner,
        ),
        (
            &[
                "myndighet",
                "polis",
                "domstol",
                "åklagar",
                "kriminalvård",
                "skatteverk",
                "försäkringskass",
                "tullverk",
                "migrationsverk",
                "försvarsmakt",
                "staten",
                "statliga",
                "tillsyn",
            ],
            AffectedGroup::Myndigheter,
        ),
        (
            &[
                "utländsk",
                "utlänning",
                "asyl",
                "uppehållstillstånd",
                "medborgarskap",
                "invandrar",
                "migrant",
            ],
            AffectedGroup::UtlandskaMedborgare,
        ),
        (
            &[
                "förening",
                "civilsamhäll",
                "ideell",
                "trossamfund",
                "studieförbund",
                "idrott",
                "kultur",
            ],
            AffectedGroup::Civilsamhalle,
        ),
    ];
    for (keywords, group) in rules {
        if keywords.iter().any(|kw| lower.contains(kw)) {
            out.push(*group);
        }
    }
    out.truncate(3);
    out
}

/// One named review body (e.g. Lagrådet, JK, SKR) and its main remark/stance from the document.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ReviewRemark {
    pub body: String,
    pub stance: DocumentEnrichmentFrictionRating,
    pub summary: String,
}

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
    /// Annual net effect on the state budget in whole SEK (negative = cost/reduced revenue,
    /// positive = saving/increased revenue, 0 = explicitly within existing budget, null = unknown).
    #[serde(default)]
    pub budget_impact_sek: Option<i64>,
    /// Short neutral Swedish sentence about the financial effect when stated in the document.
    #[serde(default)]
    pub budget_impact_summary: Option<String>,
    /// 1 to 3 canonical audience groups ("Vem påverkas") for filtering.
    #[serde(default)]
    pub affected_groups: Vec<AffectedGroup>,
    /// Named review bodies (Lagrådet, remissinstanser) and their remarks when mentioned in text.
    #[serde(default)]
    pub review_remarks: Vec<ReviewRemark>,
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
            "in_force_date",
            "budget_impact_sek",
            "budget_impact_summary",
            "affected_groups",
            "review_remarks"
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
            "budget_impact_sek": {
                "anyOf": [{ "type": "integer" }, { "type": "null" }],
                "description": "Beräknad årlig nettoeffekt för statens budget i hela kronor, ENDAST om dokumentet anger ett konkret belopp eller säger att förslaget ryms inom befintliga ramar (0). Negativt tal = ökad kostnad eller minskad intäkt för staten (t.ex. -320000000 för 320 mnkr i kostnad). Positivt tal = besparing eller ökad intäkt. Annars null."
            },
            "budget_impact_summary": {
                "anyOf": [{ "type": "string" }, { "type": "null" }],
                "description": "En kort saklig mening om de ekonomiska konsekvenserna för staten, kommuner eller hushåll om dokumentet nämner det (t.ex. 'Beräknas kosta staten 320 miljoner kronor per år.' eller 'Bedöms rymmas inom befintliga anslag.'). Annars null."
            },
            "affected_groups": {
                "type": "array",
                "minItems": 1,
                "maxItems": 3,
                "items": {
                    "type": "string",
                    "enum": ["medborgare", "barn_familj", "pensionarer", "studerande", "foretag", "kommuner", "regioner", "myndigheter", "utlandska_medborgare", "civilsamhalle"]
                },
                "description": "1 till 3 huvudgrupper som främst berörs av förslaget."
            },
            "review_remarks": {
                "type": "array",
                "maxItems": 5,
                "items": {
                    "type": "object",
                    "additionalProperties": false,
                    "required": ["body", "stance", "summary"],
                    "properties": {
                        "body": {
                            "type": "string",
                            "description": "Namn på granskande instans, t.ex. 'Lagrådet', 'Justitiekanslern', 'SKR' eller en myndighet."
                        },
                        "stance": {
                            "type": "string",
                            "enum": ["approved", "remarks", "rejected", "neutral"],
                            "description": "Instansens huvudsakliga hållning: approved = tillstyrker/inga erinringar, remarks = har synpunkter eller invändningar, rejected = avstyrker, neutral = neutral kommentar."
                        },
                        "summary": {
                            "type": "string",
                            "description": "En kort saklig mening om instansens viktigaste synpunkt eller invändning."
                        }
                    }
                },
                "description": "Namngivna remissinstanser eller Lagrådet och deras viktigaste synpunkter, ENDAST om det framgår av dokumenttexten. Annars en tom lista []."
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
        Ange budget_impact_sek bara om dokumentet anger ett konkret belopp i kronor eller att det ryms inom befintliga anslag (0); gissa aldrig siffror. \
        Välj 1–3 grupper i affected_groups som främst berörs. \
        Fyll i review_remarks endast om dokumentet uttryckligen nämner Lagrådets yttrande eller remissinstansers synpunkter/kritik; annars []. \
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
            budget_impact_sek: Some(-15_000_000),
            budget_impact_summary: Some(
                "Beräknas kosta Polismyndigheten 15 miljoner kronor per år.".into(),
            ),
            affected_groups: vec![AffectedGroup::Foretag, AffectedGroup::Myndigheter],
            review_remarks: vec![ReviewRemark {
                body: "Lagrådet".into(),
                stance: DocumentEnrichmentFrictionRating::Remarks,
                summary: "Lagrådet efterfrågade tydligare övergångsregler.".into(),
            }],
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
