// Plain-Swedish labels, formatters and the 7 legislative steps shared by every page.
import type {
  AffectedGroup,
  AiBatchStatus,
  DocumentDocType,
  FrictionLevel,
  LegislativeChainCurrentStage,
  SyncRunStatus,
} from "northstack";

export type StageKey = LegislativeChainCurrentStage;

export const STAGE_ORDER: StageKey[] = ["dir", "sou", "remiss", "lagradsremiss", "prop", "bet", "sfs"];

export const STAGE_META: Record<
  StageKey,
  {
    step: number;
    /** One or two words, used on dots and chips. */
    title: string;
    /** "Just nu: …" sentence for a case sitting in this step. */
    now: string;
    /** Short line under the title. */
    hint: string;
    /** Official document name, for journalists. */
    official: string;
    /** Who acts in this step. */
    who: string;
    /** Two-sentence explanation for /sa-blir-en-lag. */
    explain: string;
  }
> = {
  dir: {
    step: 1,
    title: "Uppdrag",
    now: "Utredning har fått sitt uppdrag",
    hint: "Regeringen ger någon i uppdrag att utreda en fråga",
    official: "Kommittédirektiv (Dir.)",
    who: "Regeringen",
    explain:
      "Allt börjar med en fråga regeringen vill lösa. I ett direktiv beskriver regeringen vad som ska utredas, av vem och när förslaget ska vara klart.",
  },
  sou: {
    step: 2,
    title: "Utredning",
    now: "Utredningen har lämnat sitt förslag",
    hint: "Experter tar fram ett förslag",
    official: "Statens offentliga utredningar (SOU) eller departementspromemoria (Ds)",
    who: "Utredare och experter",
    explain:
      "En utredare, ofta med experter och politiker från flera partier, analyserar frågan och skriver ett förslag. Resultatet publiceras som en SOU eller Ds.",
  },
  remiss: {
    step: 3,
    title: "Remiss",
    now: "Ute på remiss – andra får tycka till",
    hint: "Myndigheter, kommuner och organisationer tycker till",
    official: "Remiss",
    who: "Myndigheter, kommuner, organisationer, allmänheten",
    explain:
      "Förslaget skickas till de som berörs. Vem som helst får lämna synpunkter. Det gör att problem upptäcks innan förslaget blir lag.",
  },
  lagradsremiss: {
    step: 4,
    title: "Lagrådet",
    now: "Granskas av Lagrådet",
    hint: "Domare granskar att lagtexten håller",
    official: "Lagrådsremiss",
    who: "Lagrådet (domare från de högsta domstolarna)",
    explain:
      "Innan viktiga lagar lämnas till riksdagen granskar Lagrådet texten: är den tydlig, rättssäker och förenlig med grundlagen?",
  },
  prop: {
    step: 5,
    title: "Proposition",
    now: "Lämnad till riksdagen",
    hint: "Regeringen lämnar sitt förslag till riksdagen",
    official: "Proposition (Prop.)",
    who: "Regeringen",
    explain:
      "Regeringen väger in synpunkterna och lämnar sitt slutliga förslag, en proposition, till riksdagen. Regeringen kan föreslå – men inte besluta om lagar.",
  },
  bet: {
    step: 6,
    title: "Riksdagen",
    now: "Riksdagen har röstat",
    hint: "Ett utskott förbereder och riksdagen röstar",
    official: "Utskottsbetänkande (Bet.)",
    who: "Riksdagen",
    explain:
      "Ett av riksdagens utskott granskar förslaget och skriver ett betänkande. Sedan debatterar och röstar alla 349 ledamöter i kammaren.",
  },
  sfs: {
    step: 7,
    title: "Ny lag",
    now: "Klar – lagen är beslutad",
    hint: "Lagen publiceras och börjar gälla",
    official: "Svensk författningssamling (SFS)",
    who: "Regeringen utfärdar",
    explain:
      "När riksdagen sagt ja utfärdar regeringen lagen. Den publiceras i Svensk författningssamling och börjar gälla från ett bestämt datum.",
  },
};

/** What normally happens after a proposal reaches this step. Plain, hedged ("oftast"). */
export const STAGE_NEXT: Record<StageKey, string> = {
  dir: "Utredningen arbetar med frågan. När den är klar lämnar den ett förslag, ett betänkande. Det tar oftast ett till två år.",
  sou: "Nästa steg är oftast en remiss. Då får myndigheter, kommuner, organisationer och privatpersoner säga vad de tycker om förslaget, vanligtvis under ungefär tre månader.",
  remiss:
    "När remissvaren har kommit in bestämmer regeringen om förslaget ska bli lag. I så fall granskas lagtexten oftast av Lagrådet innan den lämnas till riksdagen.",
  lagradsremiss: "När Lagrådet har sagt sitt lämnar regeringen oftast ett färdigt lagförslag, en proposition, till riksdagen inom några veckor.",
  prop: "Ett utskott i riksdagen granskar förslaget och skriver ett betänkande. Sedan röstar riksdagen, oftast inom två till fyra månader.",
  bet: "Om riksdagen sa ja utfärdar regeringen lagen. Den publiceras i Svensk författningssamling och börjar gälla från ett bestämt datum.",
  sfs: "Klart. Lagen gäller från det datum som står i författningen.",
};

/** A plain sentence for what a document means, used in the step-by-step timeline. */
export function documentSentence(docType: DocumentDocType): string {
  switch (docType) {
    case "dir":
      return "Regeringen gav i uppdrag att utreda frågan";
    case "sou":
      return "Utredningen lämnade sitt förslag";
    case "ds":
      return "Departementet presenterade ett förslag i en promemoria";
    case "remiss":
      return "Förslaget skickades ut på remiss";
    case "lagradsremiss":
      return "Regeringen bad Lagrådet granska lagtexten";
    case "prop":
      return "Regeringen lämnade sitt lagförslag till riksdagen";
    case "bet":
      return "Riksdagens utskott granskade förslaget";
    case "sfs":
      return "Lagen publicerades i Svensk författningssamling";
    case "ip":
      return "En riksdagsledamot ställde en interpellation";
    case "fr":
      return "En riksdagsledamot ställde en skriftlig fråga";
  }
}

/** Whole days between two "YYYY-MM-DD" dates (or until today). */
export function daysBetween(fromIso: string, toIso?: string | null): number {
  const from = parseDay(fromIso);
  const to = toIso ? parseDay(toIso) : new Date();
  if (!toIso) to.setHours(0, 0, 0, 0);
  return Math.max(0, Math.round((to.getTime() - from.getTime()) / 86_400_000));
}

/** "1 dag", "45 dagar", "ca 5 månader", "ca 1,5 år". */
export function durationSv(days: number): string {
  if (days === 1) return "1 dag";
  if (days < 60) return `${days} dagar`;
  if (days < 548) return `ca ${Math.round(days / 30.4)} månader`;
  return `ca ${formatNumberSv(days / 365, 1)} år`;
}

export function stageIndex(stage: StageKey): number {
  return STAGE_ORDER.indexOf(stage);
}

export function isDecided(stage: StageKey): boolean {
  return stage === "bet" || stage === "sfs";
}

/** What happened, as a short verb phrase for the news feed. */
export function eventVerb(docType: DocumentDocType): string {
  switch (docType) {
    case "dir":
      return "Ny utredning startad";
    case "sou":
    case "ds":
      return "Utredning klar";
    case "remiss":
      return "Ute på remiss";
    case "lagradsremiss":
      return "Till Lagrådet";
    case "prop":
      return "Nytt lagförslag";
    case "bet":
      return "Riksdagen beslutar";
    case "sfs":
      return "Ny lag";
    case "ip":
      return "Interpellation";
    case "fr":
      return "Fråga från riksdagen";
  }
}

export function docTypeLabel(docType: DocumentDocType): string {
  switch (docType) {
    case "dir":
      return "Direktiv";
    case "sou":
      return "SOU";
    case "ds":
      return "Ds";
    case "remiss":
      return "Remiss";
    case "lagradsremiss":
      return "Lagrådsremiss";
    case "prop":
      return "Proposition";
    case "bet":
      return "Betänkande";
    case "sfs":
      return "SFS";
    case "ip":
      return "Interpellation";
    case "fr":
      return "Skriftlig fråga";
  }
}

/** How a step was received, in neutral words. */
export function outcomeLabel(level: FrictionLevel): string | null {
  switch (level) {
    case "approved":
      return "Fick stöd";
    case "remarks":
      return "Fick synpunkter";
    case "rejected":
      return "Avslogs";
    case "neutral":
      return null;
  }
}

/** Stance label and styling for Lagrådet / remissinstans remarks. */
export function reviewStanceMeta(level: FrictionLevel): { label: string; className: string } {
  switch (level) {
    case "approved":
      return { label: "Tillstyrker", className: "bg-emerald-50 text-emerald-800 border-emerald-200/80" };
    case "remarks":
      return { label: "Har synpunkter", className: "bg-amber-50 text-amber-900 border-amber-200/80" };
    case "rejected":
      return { label: "Avstyrker", className: "bg-rose-50 text-rose-800 border-rose-200/80" };
    case "neutral":
      return { label: "Kommentar", className: "bg-black/[0.04] text-muted-foreground border-border" };
  }
}

export const AFFECTED_GROUP_META: Record<AffectedGroup, { label: string; short: string }> = {
  medborgare: { label: "Medborgare & hushåll", short: "Medborgare" },
  barn_familj: { label: "Barn & familjer", short: "Barn & familj" },
  pensionarer: { label: "Pensionärer & äldre", short: "Pensionärer" },
  studerande: { label: "Elever & studenter", short: "Studerande" },
  foretag: { label: "Företag & näringsliv", short: "Företag" },
  kommuner: { label: "Kommuner", short: "Kommuner" },
  regioner: { label: "Regioner & sjukvård", short: "Regioner" },
  myndigheter: { label: "Statliga myndigheter", short: "Myndigheter" },
  utlandska_medborgare: { label: "Utländska medborgare", short: "Utländska medborgare" },
  civilsamhalle: { label: "Föreningar & civilsamhälle", short: "Civilsamhälle" },
};

export const AFFECTED_GROUP_ORDER = Object.keys(AFFECTED_GROUP_META) as AffectedGroup[];

export function isAffectedGroup(value: string | undefined): value is AffectedGroup {
  return !!value && value in AFFECTED_GROUP_META;
}

/** Concise Swedish budget formatting from state perspective (<0 cost, >0 saving/revenue, 0 within budget). */
export function formatBudgetSek(sek: number): string {
  if (sek === 0) return "Inom befintlig budget";
  const sign = sek > 0 ? "+" : "−";
  const abs = Math.abs(sek);
  if (abs >= 1_000_000_000) {
    const val = abs / 1_000_000_000;
    return `${sign}${formatNumberSv(val, val >= 10 ? 0 : 1)} mdkr/år`;
  }
  if (abs >= 1_000_000) {
    const val = abs / 1_000_000;
    return `${sign}${formatNumberSv(val, val >= 10 ? 0 : 1)} mnkr/år`;
  }
  if (abs >= 1_000) {
    return `${sign}${formatNumberSv(Math.round(abs / 1_000))} tkr/år`;
  }
  return `${sign}${formatNumberSv(abs)} kr/år`;
}

/** Plain-Swedish everyday scope for every ministry. */
export function departmentPlainScope(code: string): string {
  switch (code) {
    case "SB":
      return "Leder och samordnar regeringen, EU-frågor";
    case "Ju":
      return "Polis, domstolar, kriminalvård och migration";
    case "Fi":
      return "Statens budget, skatter, banker och kommuner";
    case "S":
      return "Vård, äldreomsorg, socialtjänst och försäkringar";
    case "Fö":
      return "Försvarsmakten och samhällets krisberedskap";
    case "KN":
      return "Energi, klimat, miljö och företagande";
    case "LI":
      return "Vägar, järnväg, bostäder, jordbruk och skog";
    case "U":
      return "Skola, universitet, forskning och integration";
    case "UD":
      return "Utrikespolitik, handel och bistånd";
    case "A":
      return "Jobb, arbetsmiljö och a-kassa";
    case "Ku":
      return "Kultur, medier, idrott och demokrati";
    default:
      return "Ett av regeringens ansvarsområden";
  }
}

/** Full Swedish ministry name (keeps "Statsministerns kansli" for Statsrådsberedningen). */
export function shortDepartmentName(name: string): string {
  if (name === "Statsrådsberedningen") return "Statsministerns kansli";
  return name;
}

export const COMMITTEE_NAMES: Record<string, string> = {
  AU: "Arbetsmarknadsutskottet",
  CU: "Civilutskottet",
  FiU: "Finansutskottet",
  FöU: "Försvarsutskottet",
  JuU: "Justitieutskottet",
  KrU: "Kulturutskottet",
  KU: "Konstitutionsutskottet",
  MJU: "Miljö- och jordbruksutskottet",
  NU: "Näringsutskottet",
  SfU: "Socialförsäkringsutskottet",
  SkU: "Skatteutskottet",
  SoU: "Socialutskottet",
  TU: "Trafikutskottet",
  UbU: "Utbildningsutskottet",
  UU: "Utrikesutskottet",
};

export function committeeName(code: string | null | undefined): string | null {
  if (!code) return null;
  return COMMITTEE_NAMES[code] ?? code;
}

export const PARTY_NAMES: Record<string, string> = {
  M: "Moderaterna",
  KD: "Kristdemokraterna",
  L: "Liberalerna",
  C: "Centerpartiet",
  S: "Socialdemokraterna",
  SD: "Sverigedemokraterna",
  V: "Vänsterpartiet",
  MP: "Miljöpartiet",
};

/** Official-ish party colors, used only as small dots. */
export function partyColor(party: string | null | undefined): string {
  switch (party?.toUpperCase()) {
    case "M":
      return "#1B49DD";
    case "KD":
      return "#005EA1";
    case "L":
      return "#006AB3";
    case "C":
      return "#009933";
    case "S":
      return "#E8112D";
    case "SD":
      return "#DDDD00";
    case "V":
      return "#DA291C";
    case "MP":
      return "#83CF39";
    default:
      return "#A1A1AA";
  }
}

export function syncStatusLabel(status: SyncRunStatus): string {
  switch (status) {
    case "running":
      return "Pågår";
    case "succeeded":
      return "Lyckades";
    case "partial":
      return "Delvis";
    case "failed":
      return "Misslyckades";
  }
}

export function aiBatchStatusLabel(status: AiBatchStatus): string {
  switch (status) {
    case "submitted":
      return "Inskickad";
    case "in_progress":
      return "Bearbetas";
    case "finalizing":
      return "Slutförs";
    case "completed":
      return "Klar";
    case "failed":
      return "Misslyckades";
    case "expired":
      return "Utgången";
    case "cancelled":
      return "Avbruten";
  }
}

export function formatNumberSv(value: number, decimals = 0): string {
  return value.toLocaleString("sv-SE", {
    minimumFractionDigits: decimals,
    maximumFractionDigits: decimals,
  });
}

function parseDay(iso: string): Date {
  // Dates arrive as "YYYY-MM-DD"; parse as local midnight so "idag" is correct.
  const [y = 1970, m = 1, d = 1] = iso.slice(0, 10).split("-").map(Number);
  return new Date(y, m - 1, d);
}

/** "12 mars 2025" */
export function formatDateSv(iso: string | null | undefined): string {
  if (!iso) return "—";
  return parseDay(iso).toLocaleDateString("sv-SE", { day: "numeric", month: "long", year: "numeric" });
}

/** "Idag", "Igår", "3 dec" or "3 dec 2024". */
export function relativeDateSv(iso: string): string {
  const d = parseDay(iso);
  const today = new Date();
  today.setHours(0, 0, 0, 0);
  const diff = Math.round((today.getTime() - d.getTime()) / 86_400_000);
  if (diff === 0) return "Idag";
  if (diff === 1) return "Igår";
  const sameYear = d.getFullYear() === today.getFullYear();
  return d.toLocaleDateString("sv-SE", {
    day: "numeric",
    month: "short",
    ...(sameYear ? {} : { year: "numeric" }),
  });
}

/** True when "YYYY-MM-DD" is strictly after today's local date. */
export function isFutureDate(iso: string): boolean {
  const d = parseDay(iso);
  const today = new Date();
  today.setHours(0, 0, 0, 0);
  return d.getTime() > today.getTime();
}

/** "Senast 3 dec." for past/today dates, "Planerat 16 dec." for future scheduled dates. */
export function latestDateLabelSv(iso: string): string {
  const rel = relativeDateSv(iso).toLowerCase();
  return isFutureDate(iso) ? `Planerat ${rel}` : `Senast ${rel}`;
}

/** "sedan oktober 2022" */
export function sinceSv(iso: string): string {
  return `sedan ${parseDay(iso).toLocaleDateString("sv-SE", { month: "long", year: "numeric" })}`;
}

export function formatTimestampSv(iso: string | null | undefined): string {
  if (!iso) return "—";
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  return d.toLocaleString("sv-SE", {
    day: "numeric",
    month: "short",
    hour: "2-digit",
    minute: "2-digit",
  });
}

export function initialsFromName(fullName: string): string {
  return fullName
    .split(/\s+/)
    .filter(Boolean)
    .slice(0, 2)
    .map((p) => p[0]?.toUpperCase() ?? "")
    .join("");
}

/** Lower-case, accent-insensitive text for client-side search. */
export function normalizeSearch(text: string): string {
  return text.toLowerCase().normalize("NFD").replace(/[̀-ͯ]/g, "");
}
