// "/sa-blir-en-lag": the legislative process explained in seven plain steps, with live examples.
import { api } from "northstack";
import { cn } from "@/lib/utils";
import { STAGE_META, STAGE_ORDER, shortDepartmentName } from "../components/labels";
import { MoreLink, PageIntro, Portrait } from "../components/ui";

export default function HowALawIsMadePage() {
  const { cases } = api.gov.cases.useQuery(null);

  return (
    <div className="space-y-16">
      <title>Så blir en idé en lag · Regeringskollen</title>
      <PageIntro
        eyebrow="Förklarat på fem minuter"
        title="Så blir en idé en lag"
        lead="Regeringen styr landet, men det är riksdagen som stiftar lagar. Vägen från idé till lag går nästan alltid genom samma sju steg – och tar ofta ett par år."
      />

      <div className="grid gap-4 sm:grid-cols-2">
        <div className="rounded-2xl bg-surface p-6">
          <p className="text-sm font-semibold text-foreground">Regeringen föreslår</p>
          <p className="mt-1 text-sm leading-relaxed text-muted-foreground">
            Regeringen utreder frågor och skriver lagförslag. Den kan inte själv besluta om nya lagar.
          </p>
        </div>
        <div className="rounded-2xl bg-surface p-6">
          <p className="text-sm font-semibold text-foreground">Riksdagen beslutar</p>
          <p className="mt-1 text-sm leading-relaxed text-muted-foreground">
            Riksdagens 349 ledamöter, som du väljer vart fjärde år, röstar ja eller nej till förslagen.
          </p>
        </div>
      </div>

      <ol className="relative">
        {STAGE_ORDER.map((s, i) => {
          const meta = STAGE_META[s];
          const here = cases.filter((c) => c.currentStage === s);
          const examples = here.slice(0, 3);
          const last = i === STAGE_ORDER.length - 1;
          return (
            <li key={s} id={s} className="relative grid grid-cols-[3rem_1fr] gap-5 pb-14 sm:grid-cols-[4rem_1fr]">
              {!last && <span className="absolute left-6 top-14 bottom-0 w-px bg-border sm:left-8" aria-hidden />}
              <span
                className={cn(
                  "relative z-10 flex h-12 w-12 items-center justify-center rounded-full text-lg font-semibold sm:h-16 sm:w-16 sm:text-xl",
                  last ? "bg-primary text-primary-foreground" : "border border-border bg-white text-foreground",
                )}
              >
                {meta.step}
              </span>
              <div className="pt-1 sm:pt-3">
                <h2 className="text-2xl font-semibold tracking-tight">{meta.title}</h2>
                <p className="mt-1 text-base text-muted-foreground">{meta.hint}</p>
                <p className="mt-4 max-w-2xl leading-relaxed text-foreground/90">{meta.explain}</p>
                <dl className="mt-4 flex flex-wrap gap-x-8 gap-y-2 text-sm">
                  <div>
                    <dt className="inline text-muted-foreground">Vem: </dt>
                    <dd className="inline text-foreground">{meta.who}</dd>
                  </div>
                  <div>
                    <dt className="inline text-muted-foreground">Dokument: </dt>
                    <dd className="inline text-foreground">{meta.official}</dd>
                  </div>
                </dl>

                <div className="mt-6 rounded-2xl border border-border p-5">
                  <p className="text-sm font-medium text-foreground">
                    Just nu: <span className="tabular-nums">{here.length}</span> förslag i det här steget
                  </p>
                  {examples.length > 0 && (
                    <ul className="mt-3 space-y-3">
                      {examples.map((c) => (
                        <li key={c.id}>
                          <a href={`/arende/${c.slug}`} className="group flex items-center gap-3">
                            {c.leadMinister && <Portrait name={c.leadMinister.fullName} url={c.leadMinister.portraitUrl} size="sm" />}
                            <span className="min-w-0">
                              <span className="block truncate text-sm text-foreground group-hover:text-primary">
                                {c.aiHeadline || c.title}
                              </span>
                              {c.departmentName && (
                                <span className="block text-xs text-muted-foreground">{shortDepartmentName(c.departmentName)}</span>
                              )}
                            </span>
                          </a>
                        </li>
                      ))}
                    </ul>
                  )}
                  {here.length > examples.length && (
                    <div className="mt-4">
                      <MoreLink href={`/lagforslag?steg=${s}`}>Visa alla {here.length}</MoreLink>
                    </div>
                  )}
                </div>
              </div>
            </li>
          );
        })}
      </ol>

      <div className="rounded-2xl bg-surface p-6 sm:p-8">
        <h2 className="text-xl font-semibold tracking-tight">Bra att veta: ministrar styr inte myndigheter</h2>
        <p className="mt-2 max-w-2xl leading-relaxed text-muted-foreground">
          I Sverige får en enskild minister inte bestämma hur en myndighet, som Polisen eller Skatteverket, ska hantera ett
          enskilt ärende. Myndigheterna styrs av hela regeringen tillsammans, genom lagar, förordningar och årliga
          uppdrag. Det kallas förbudet mot ministerstyre och står i regeringsformen (12 kap. 2 §).
        </p>
      </div>
    </div>
  );
}
