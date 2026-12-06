import type {
  AiBatchStatus,
  ChainDocumentLinkSource,
  ChainDocumentStage,
  DocumentDocType,
  DocumentSourceSystem,
  FrictionLevel,
  LegislativeChainCurrentStage,
  SyncRunStatus,
} from "northstack";

export type StageKey = LegislativeChainCurrentStage;

export const STAGE_ORDER: StageKey[] = [
  "dir",
  "sou",
  "remiss",
  "lagradsremiss",
  "prop",
  "bet",
  "sfs",
];

export const STAGE_META: Record<
  StageKey,
  {
    step: number;
    short: string;
    plainTitle: string;
    plainHint: string;
    label: string;
    barColor: string;
    badgeClass: string;
  }
> = {
  dir: {
    step: 1,
    short: "Dir",
    plainTitle: "Uppdrag",
    plainHint: "Regeringen startar en utredning",
    label: "Kommittédirektiv",
    barColor: "bg-slate-400",
    badgeClass: "border-slate-500/30 bg-slate-500/15 text-slate-300",
  },
  sou: {
    step: 2,
    short: "SOU/Ds",
    plainTitle: "Utredning",
    plainHint: "Experter lämnar ett förslag",
    label: "Utredning (SOU/Ds)",
    barColor: "bg-indigo-400",
    badgeClass: "border-indigo-500/30 bg-indigo-500/15 text-indigo-300",
  },
  remiss: {
    step: 3,
    short: "Remiss",
    plainTitle: "Remiss",
    plainHint: "Myndigheter & kommuner tycker till",
    label: "Remiss",
    barColor: "bg-violet-400",
    badgeClass: "border-violet-500/30 bg-violet-500/15 text-violet-300",
  },
  lagradsremiss: {
    step: 4,
    short: "Lagråd",
    plainTitle: "Granskning",
    plainHint: "Domare i Lagrådet prövar lagtexten",
    label: "Lagrådsremiss",
    barColor: "bg-amber-400",
    badgeClass: "border-amber-500/30 bg-amber-500/15 text-amber-300",
  },
  prop: {
    step: 5,
    short: "Prop",
    plainTitle: "Lagförslag",
    plainHint: "Regeringen lämnar förslag till riksdagen",
    label: "Proposition",
    barColor: "bg-sky-400",
    badgeClass: "border-sky-500/30 bg-sky-500/15 text-sky-300",
  },
  bet: {
    step: 6,
    short: "Bet",
    plainTitle: "Beslut",
    plainHint: "Utskott bereder & riksdagen röstar",
    label: "Betänkande",
    barColor: "bg-emerald-400",
    badgeClass: "border-emerald-500/30 bg-emerald-500/15 text-emerald-300",
  },
  sfs: {
    step: 7,
    short: "SFS",
    plainTitle: "Ny lag",
    plainHint: "Lag eller förordning träder i kraft",
    label: "Lag / Förordning (SFS)",
    barColor: "bg-teal-300",
    badgeClass: "border-teal-500/30 bg-teal-500/15 text-teal-200",
  },
};

/** Plain-Swedish everyday scope description for every Swedish ministry. */
export function departmentPlainScope(code: string): string {
  switch (code) {
    case "SB":
      return "Statsministerns kansli, regeringssamordning & EU-frågor";
    case "Ju":
      return "Polis, domstolar, kriminalvård, lagar & migration";
    case "Fi":
      return "Statsbudget, skatter, finansmarknad, kommuner & konsument";
    case "S":
      return "Sjukvård, äldreomsorg, socialtjänst, pension & bidrag";
    case "Fö":
      return "Försvarsmakten, militärt & civilt försvar samt krisberedskap";
    case "KN":
      return "Energi, elnät, klimat, miljö, innovation & näringsliv";
    case "LI":
      return "Vägar, järnväg, bostäder, telekom, jordbruk & skog";
    case "U":
      return "Skola, förskola, universitet, forskning & integration";
    case "UD":
      return "Utrikespolitik, säkerhet, utrikeshandel & bistånd";
    case "A":
      return "Arbetsmarknad, arbetsmiljö, a-kassa & diskriminering";
    case "Ku":
      return "Kultur, medier, idrott, civilsamhälle & barnets rättigheter";
    default:
      return "Statligt sakområde inom Regeringskansliet";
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

export function aiBatchStatusClass(status: AiBatchStatus): string {
  switch (status) {
    case "completed":
      return "border-emerald-500/30 bg-emerald-500/15 text-emerald-300";
    case "submitted":
    case "in_progress":
    case "finalizing":
      return "border-sky-500/30 bg-sky-500/15 text-sky-300";
    case "expired":
    case "cancelled":
      return "border-amber-500/30 bg-amber-500/15 text-amber-300";
    case "failed":
      return "border-rose-500/30 bg-rose-500/15 text-rose-300";
  }
}

export function stageLabel(stage: ChainDocumentStage | LegislativeChainCurrentStage): string {
  return STAGE_META[stage].label;
}

export function docTypeLabel(docType: DocumentDocType): string {
  switch (docType) {
    case "dir":
      return "Dir.";
    case "sou":
      return "SOU";
    case "ds":
      return "Ds";
    case "remiss":
      return "Remiss";
    case "lagradsremiss":
      return "Lagrådsremiss";
    case "prop":
      return "Prop.";
    case "bet":
      return "Bet.";
    case "sfs":
      return "SFS";
    case "ip":
      return "Interpellation";
    case "fr":
      return "Skriftlig fråga";
  }
}

export function docTypeBadgeClass(docType: DocumentDocType): string {
  switch (docType) {
    case "dir":
      return STAGE_META.dir.badgeClass;
    case "sou":
    case "ds":
      return STAGE_META.sou.badgeClass;
    case "remiss":
      return STAGE_META.remiss.badgeClass;
    case "lagradsremiss":
      return STAGE_META.lagradsremiss.badgeClass;
    case "prop":
      return STAGE_META.prop.badgeClass;
    case "bet":
      return STAGE_META.bet.badgeClass;
    case "sfs":
      return STAGE_META.sfs.badgeClass;
    case "ip":
      return "border-cyan-500/30 bg-cyan-500/10 text-cyan-300";
    case "fr":
      return "border-zinc-500/30 bg-zinc-500/15 text-zinc-300";
  }
}

export function frictionLabel(level: FrictionLevel): string {
  switch (level) {
    case "approved":
      return "Tillstyrkt";
    case "remarks":
      return "Anmärkning";
    case "rejected":
      return "Avslag";
    case "neutral":
      return "Neutral";
  }
}

export function frictionBadgeClass(level: FrictionLevel): string {
  switch (level) {
    case "approved":
      return "border-emerald-500/30 bg-emerald-500/15 text-emerald-300";
    case "remarks":
      return "border-amber-500/30 bg-amber-500/15 text-amber-300";
    case "rejected":
      return "border-rose-500/30 bg-rose-500/15 text-rose-300";
    case "neutral":
      return "border-zinc-500/30 bg-zinc-500/15 text-zinc-300";
  }
}

export function linkSourceLabel(src: ChainDocumentLinkSource): string {
  switch (src) {
    case "riksdagen_ref":
      return "Riksdagens referens";
    case "g0v_chain":
      return "Regeringen/g0v-kedja";
    case "regex_citation":
      return "Beteckningslänkning";
    case "anchor":
      return "Huvuddokument";
  }
}

export function sourceSystemLabel(sys: DocumentSourceSystem): string {
  switch (sys) {
    case "riksdagen":
      return "data.riksdagen.se";
    case "g0v":
      return "g0v.se / regeringen.se";
    case "regeringen":
      return "regeringen.se";
  }
}

export function syncStatusLabel(status: SyncRunStatus): string {
  switch (status) {
    case "running":
      return "Körs";
    case "succeeded":
      return "Lyckades";
    case "partial":
      return "Delvis";
    case "failed":
      return "Misslyckades";
  }
}

export function syncStatusClass(status: SyncRunStatus): string {
  switch (status) {
    case "succeeded":
      return "border-emerald-500/30 bg-emerald-500/15 text-emerald-300";
    case "partial":
      return "border-amber-500/30 bg-amber-500/15 text-amber-300";
    case "running":
      return "border-sky-500/30 bg-sky-500/15 text-sky-300";
    case "failed":
      return "border-rose-500/30 bg-rose-500/15 text-rose-300";
  }
}

export function partyDotColor(party: string | null | undefined): string {
  switch (party?.toUpperCase()) {
    case "M":
      return "bg-sky-400";
    case "KD":
      return "bg-blue-500";
    case "L":
      return "bg-cyan-400";
    case "C":
      return "bg-emerald-400";
    case "S":
      return "bg-rose-500";
    case "SD":
      return "bg-amber-400";
    case "V":
      return "bg-red-600";
    case "MP":
      return "bg-green-500";
    default:
      return "bg-zinc-400";
  }
}

export function partyBadgeClass(party: string | null | undefined): string {
  switch (party?.toUpperCase()) {
    case "M":
      return "border-sky-500/30 bg-sky-500/10 text-sky-300";
    case "KD":
      return "border-blue-500/30 bg-blue-500/10 text-blue-300";
    case "L":
      return "border-cyan-500/30 bg-cyan-500/10 text-cyan-300";
    case "C":
      return "border-emerald-500/30 bg-emerald-500/10 text-emerald-300";
    case "S":
      return "border-rose-500/30 bg-rose-500/10 text-rose-300";
    case "SD":
      return "border-amber-500/30 bg-amber-500/10 text-amber-300";
    case "V":
      return "border-red-500/30 bg-red-500/10 text-red-300";
    case "MP":
      return "border-green-500/30 bg-green-500/10 text-green-300";
    default:
      return "border-zinc-600/40 bg-zinc-500/10 text-zinc-300";
  }
}

export function formatNumberSv(value: number, decimals = 1): string {
  return value.toLocaleString("sv-SE", {
    minimumFractionDigits: decimals,
    maximumFractionDigits: decimals,
  });
}

export function formatTimestampSv(iso: string | null | undefined): string {
  if (!iso) return "—";
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  return d.toLocaleString("sv-SE", {
    year: "numeric",
    month: "2-digit",
    day: "2-digit",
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
