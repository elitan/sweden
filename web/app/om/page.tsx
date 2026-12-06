// "/om": what this is, where the data comes from, how numbers are calculated, and how AI is used.
import { MoreLink, PageIntro, SourceLink } from "../components/ui";

const SOURCES = [
  {
    name: "Riksdagens öppna data",
    url: "https://data.riksdagen.se",
    what: "Propositioner, betänkanden, beslut, frågor och interpellationer samt uppgifter om statsråd och porträttbilder.",
  },
  {
    name: "Regeringen.se",
    url: "https://www.regeringen.se",
    what: "Statsråd, statssekreterare och departementens ansvarsområden.",
  },
  {
    name: "g0v.se",
    url: "https://g0v.se",
    what: "Maskinläsbara flöden av regeringens direktiv, utredningar (SOU), remisser och lagrådsremisser.",
  },
  {
    name: "Myndighetsregistret (SCB) och regeringen.se",
    url: "https://www.regeringen.se/myndigheter-med-flera/",
    what: "Vilka myndigheter som hör till vilket departement.",
  },
];

const METHOD = [
  {
    q: "Hur kopplas dokument ihop till ett lagförslag?",
    a: "Dokument länkas automatiskt via riksdagens egna referenser och via beteckningar som nämns i texten, till exempel ”SOU 2025:12” eller ”Dir. 2024:88”. Ett lagförslag visas i det senaste steg vi hittat ett dokument för.",
  },
  {
    q: "Hur räknas svarstiden på riksdagens frågor?",
    a: "Antal kalenderdagar mellan att en riksdagsledamot lämnar in en skriftlig fråga eller interpellation och att statsrådet svarar. Obesvarade frågor räknas separat och påverkar inte snittet.",
  },
  {
    q: "Varför jämför ni inte ministrar med betyg?",
    a: "Vi visar fakta och jämförelser med snittet – aldrig betyg. Ett departement med få förslag är inte ”sämre”; det kan ha andra uppdrag. Siffror med för litet underlag visas inte.",
  },
  {
    q: "Vad händer när en minister byts ut?",
    a: "Dokument hör till departementet, inte till personen. Därför finns historiken kvar även efter en regeringsombildning, och varje statsråds uppdrag har ett start- och slutdatum.",
  },
];

export default function AboutPage() {
  return (
    <div className="space-y-16">
      <title>Om Regeringskollen</title>
      <PageIntro
        title="Om Regeringskollen"
        lead="Regeringskollen gör det enkelt att följa vad Sveriges regering gör – för dig som medborgare, journalist, politiskt intresserad eller själv arbetar i Regeringskansliet."
      />

      <section className="grid gap-4 sm:grid-cols-3">
        {[
          ["Oberoende", "Ingen koppling till regeringen eller något parti. Vi visar fakta, inte åsikter."],
          ["Öppna källor", "Allt hämtas automatiskt från offentliga källor och länkar till originalet."],
          ["Begripligt", "Vi förklarar på vanlig svenska. Detaljerna finns kvar för den som vill gräva."],
        ].map(([t, b]) => (
          <div key={t} className="rounded-2xl bg-surface p-6">
            <p className="font-semibold">{t}</p>
            <p className="mt-1 text-sm leading-relaxed text-muted-foreground">{b}</p>
          </div>
        ))}
      </section>

      <section id="ai" className="max-w-3xl scroll-mt-24">
        <h2 className="text-2xl font-semibold tracking-tight">Om sammanfattningarna</h2>
        <p className="mt-3 leading-relaxed text-foreground/90">
          Många dokument från regeringen och riksdagen är långa och skrivna på byråkratiska. För att göra dem lättare att
          förstå visar vi korta sammanfattningar på vanlig svenska. Sammanfattningarna skapas med hjälp av AI (en
          språkmodell) utifrån originaldokumentet.
        </p>
        <p className="mt-3 leading-relaxed text-foreground/90">
          AI kan göra fel eller förenkla för mycket. Därför länkar vi alltid till originalet, och det är originalet som
          gäller. Hittar du ett fel? Utgå från källan – och hör gärna av dig.
        </p>
      </section>

      <section id="kallor" className="scroll-mt-24">
        <h2 className="text-2xl font-semibold tracking-tight">Källor</h2>
        <ul className="mt-6 divide-y divide-border border-y border-border">
          {SOURCES.map((s) => (
            <li key={s.name} className="flex flex-col gap-1 py-5 sm:flex-row sm:items-start sm:justify-between sm:gap-8">
              <div>
                <p className="font-medium">{s.name}</p>
                <p className="mt-0.5 text-sm text-muted-foreground">{s.what}</p>
              </div>
              <SourceLink href={s.url}>{s.url.replace(/^https:\/\/(www\.)?/, "").replace(/\/$/, "")}</SourceLink>
            </li>
          ))}
        </ul>
      </section>

      <section id="metod" className="max-w-3xl scroll-mt-24">
        <h2 className="text-2xl font-semibold tracking-tight">Så räknar vi</h2>
        <dl className="mt-6 space-y-6">
          {METHOD.map((m) => (
            <div key={m.q}>
              <dt className="font-medium">{m.q}</dt>
              <dd className="mt-1 leading-relaxed text-muted-foreground">{m.a}</dd>
            </div>
          ))}
        </dl>
        <div className="mt-8">
          <MoreLink href="/status">Driftstatus och senaste hämtning</MoreLink>
        </div>
      </section>
    </div>
  );
}
