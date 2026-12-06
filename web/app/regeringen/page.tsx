// "/regeringen": who runs Sweden – the cabinet as faces, grouped by department.
import { ArrowUpRight } from "lucide-react";
import { api, type MinisterBadge, type OrgDepartmentNode } from "northstack";
import { PARTY_NAMES, departmentPlainScope, partyColor } from "../components/labels";
import { PageIntro, PartyTag, Portrait } from "../components/ui";

export default function GovernmentPage() {
  const { primeMinister, primeMinistersOffice, departments } = api.gov.orgChart.useQuery(null);
  const all: MinisterBadge[] = [
    ...(primeMinistersOffice?.ministers ?? []),
    ...departments.flatMap((d) => d.ministers),
  ];
  const byParty = new Map<string, number>();
  for (const m of all) byParty.set(m.party ?? "–", (byParty.get(m.party ?? "–") ?? 0) + 1);
  const parties = [...byParty.entries()].sort((a, b) => b[1] - a[1]);
  const pmColleagues = primeMinistersOffice?.ministers.filter((m) => m.id !== primeMinister?.id) ?? [];

  return (
    <div className="space-y-16">
      <title>Regeringen · Regeringskollen</title>
      <PageIntro
        title="Regeringen"
        lead={`${all.length} statsråd leder ${departments.length + (primeMinistersOffice ? 1 : 0)} departement. Tillsammans styr de Sverige och lägger fram förslag till riksdagen.`}
      />

      {primeMinister && (
        <section className="grid gap-8 rounded-3xl bg-surface p-6 sm:p-10 md:grid-cols-[auto_1fr] md:items-center">
          <a href={`/minister/${primeMinister.slug}`} className="group flex items-center gap-6">
            <Portrait name={primeMinister.fullName} url={primeMinister.portraitUrl} size="xl" className="ring-4 ring-white" />
            <div>
              <p className="text-sm font-medium text-primary">Statsminister</p>
              <p className="mt-1 text-3xl font-semibold tracking-tight group-hover:text-primary">{primeMinister.fullName}</p>
              <p className="mt-1 text-sm">
                <PartyTag party={primeMinister.party} />
              </p>
            </div>
          </a>
          <div className="md:border-l md:border-border md:pl-8">
            <p className="text-sm leading-relaxed text-muted-foreground">
              Statsministern leder regeringen och utser de andra statsråden. Statsrådsberedningen samordnar arbetet mellan
              departementen.
            </p>
            {pmColleagues.length > 0 && (
              <div className="mt-4 flex flex-wrap gap-6">
                {pmColleagues.map((m) => (
                  <MinisterTile key={m.id} m={m} compact />
                ))}
              </div>
            )}
          </div>
        </section>
      )}

      {parties.length > 0 && (
        <section>
          <h2 className="text-sm font-semibold text-foreground">Partier i regeringen</h2>
          <div className="mt-3 flex h-3 overflow-hidden rounded-full">
            {parties.map(([party, n]) => (
              <span key={party} style={{ width: `${(n / all.length) * 100}%`, backgroundColor: partyColor(party) }} title={`${party}: ${n}`} />
            ))}
          </div>
          <ul className="mt-3 flex flex-wrap gap-x-6 gap-y-1 text-sm text-muted-foreground">
            {parties.map(([party, n]) => (
              <li key={party} className="inline-flex items-center gap-2">
                <span className="h-2.5 w-2.5 rounded-full" style={{ backgroundColor: partyColor(party) }} />
                {PARTY_NAMES[party] ?? party} <span className="tabular-nums text-foreground">{n}</span>
              </li>
            ))}
          </ul>
        </section>
      )}

      <section className="space-y-6">
        <h2 className="text-2xl font-semibold tracking-tight">Departementen</h2>
        <div className="grid gap-6 lg:grid-cols-2">
          {departments.map((d) => (
            <DepartmentCard key={d.id} d={d} />
          ))}
        </div>
      </section>

      <section className="rounded-3xl bg-surface p-6 sm:p-10">
        <h2 className="text-lg font-semibold tracking-tight">Myndigheterna styrs gemensamt</h2>
        <p className="mt-2 max-w-3xl text-sm leading-relaxed text-muted-foreground">
          Varje myndighet hör till ett departement, men en enskild minister får inte styra hur en myndighet hanterar ett
          ärende. Myndigheterna styrs av hela regeringen tillsammans (regeringsformen 12 kap. 2 §).{" "}
          <a href="/sa-blir-en-lag" className="text-primary hover:underline">
            Läs mer om hur det fungerar
          </a>
        </p>
      </section>
    </div>
  );
}

function MinisterTile({ m, compact }: { m: MinisterBadge; compact?: boolean }) {
  return (
    <a href={`/minister/${m.slug}`} className="group flex items-center gap-3">
      <Portrait name={m.fullName} url={m.portraitUrl} size={compact ? "md" : "lg"} />
      <span className="min-w-0">
        <span className="block font-medium leading-tight text-foreground group-hover:text-primary">{m.fullName}</span>
        <span className="block text-sm text-muted-foreground">{m.roleTitle}</span>
        <span className="text-xs">
          <PartyTag party={m.party} />
        </span>
      </span>
    </a>
  );
}

function DepartmentCard({ d }: { d: OrgDepartmentNode }) {
  const ongoing = d.kpis.pipeline.total - d.kpis.pipeline.bet - d.kpis.pipeline.sfs;
  return (
    <article id={d.slug} className="scroll-mt-24 rounded-3xl bg-surface p-6 sm:p-8">
      <div className="flex items-start justify-between gap-4">
        <div>
          <h3 className="text-lg font-semibold tracking-tight">
            <a href={`/departement/${d.slug}`} className="hover:text-primary hover:underline">
              {d.name}
            </a>
          </h3>
          <p className="mt-0.5 text-sm text-muted-foreground">{departmentPlainScope(d.code)}</p>
        </div>
        <a href={`/lagforslag?dep=${encodeURIComponent(d.code)}`} className="shrink-0 rounded-full bg-accent px-3 py-1 text-xs font-medium text-accent-foreground hover:opacity-80">
          {ongoing} förslag på gång
        </a>
      </div>

      <div className="mt-6 grid gap-5 sm:grid-cols-2">
        {d.ministers.map((m) => (
          <MinisterTile key={m.id} m={m} />
        ))}
      </div>

      <div className="mt-6 divide-y divide-border border-t border-border text-sm">
        {d.politicalStaff.length > 0 && (
          <details className="group py-3">
            <summary className="flex cursor-pointer list-none items-center justify-between text-foreground">
              Statssekreterare <span className="text-muted-foreground tabular-nums">{d.politicalStaff.length} <span className="inline-block transition-transform group-open:rotate-90">›</span></span>
            </summary>
            <ul className="mt-3 space-y-1.5 text-muted-foreground">
              {d.politicalStaff.map((s) => (
                <li key={s.id}>
                  <span className="text-foreground">{s.fullName}</span>
                  {s.reportsToName && <span> · åt {s.reportsToName}</span>}
                </li>
              ))}
            </ul>
          </details>
        )}
        {d.agencies.length > 0 && (
          <details className="group py-3">
            <summary className="flex cursor-pointer list-none items-center justify-between text-foreground">
              Myndigheter <span className="text-muted-foreground tabular-nums">{d.agencies.length} <span className="inline-block transition-transform group-open:rotate-90">›</span></span>
            </summary>
            <ul className="mt-3 grid gap-x-4 gap-y-1.5 text-muted-foreground sm:grid-cols-2">
              {d.agencies.map((a) => (
                <li key={a.id}>
                  <a href={a.sourceUrl} target="_blank" rel="noreferrer" className="hover:text-primary">
                    {a.name}
                  </a>
                </li>
              ))}
            </ul>
          </details>
        )}
        {d.sourceUrl && (
          <div className="py-3">
            <a href={d.sourceUrl} target="_blank" rel="noreferrer" className="inline-flex items-center gap-1 text-primary hover:underline">
              Departementet på regeringen.se <ArrowUpRight className="h-3.5 w-3.5" />
            </a>
          </div>
        )}
      </div>
    </article>
  );
}
