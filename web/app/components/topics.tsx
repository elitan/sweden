// Everyday topics ("ämnen"): how ordinary people look for things – "skola", "vård" – not by department.
import {
  Briefcase,
  Globe2,
  GraduationCap,
  HeartPulse,
  Home,
  Landmark,
  Leaf,
  type LucideIcon,
  Plane,
  Scale,
  Shield,
  Users,
  Wallet,
} from "lucide-react";
import type { DocumentEnrichmentTopic } from "northstack";
import { cn } from "@/lib/utils";

export type TopicKey = DocumentEnrichmentTopic;

export const TOPIC_META: Record<TopicKey, { label: string; short: string; hint: string; icon: LucideIcon }> = {
  vard: { label: "Vård och omsorg", short: "Vård", hint: "Sjukvård, äldreomsorg, tandvård, apotek", icon: HeartPulse },
  skola: { label: "Skola och utbildning", short: "Skola", hint: "Förskola, skola, högskola, forskning", icon: GraduationCap },
  brott: { label: "Brott och trygghet", short: "Brott", hint: "Polis, straff, domstolar, kriminalvård", icon: Scale },
  ekonomi: { label: "Ekonomi och skatter", short: "Ekonomi", hint: "Skatter, statens budget, banker", icon: Wallet },
  arbete: { label: "Jobb och företag", short: "Jobb", hint: "Arbetsmarknad, a-kassa, företagande", icon: Briefcase },
  familj: { label: "Familj och trygghet", short: "Familj", hint: "Barn, föräldrar, pension, sjukpenning", icon: Users },
  boende: { label: "Bostad och trafik", short: "Bostad", hint: "Bostäder, vägar, tåg, post", icon: Home },
  miljo: { label: "Klimat, miljö och energi", short: "Miljö", hint: "Klimat, el, natur, jordbruk, djur", icon: Leaf },
  migration: { label: "Migration", short: "Migration", hint: "Asyl, uppehållstillstånd, medborgarskap", icon: Plane },
  forsvar: { label: "Försvar och beredskap", short: "Försvar", hint: "Försvaret, krisberedskap, säkerhet", icon: Shield },
  demokrati: { label: "Demokrati och kultur", short: "Demokrati", hint: "Val, grundlagar, myndigheter, kultur, medier", icon: Landmark },
  omvarld: { label: "EU och omvärlden", short: "EU", hint: "EU, utrikespolitik, bistånd, handel", icon: Globe2 },
};

export const TOPIC_ORDER = Object.keys(TOPIC_META) as TopicKey[];

export function isTopic(value: string | undefined): value is TopicKey {
  return !!value && value in TOPIC_META;
}

/** Small chip with the topic's icon, linking to all proposals in that topic. */
export function TopicTag({ topic, link = true, className }: { topic: TopicKey | null | undefined; link?: boolean; className?: string }) {
  if (!topic) return null;
  const { short, icon: Icon, label } = TOPIC_META[topic];
  const cls = cn(
    "relative z-10 inline-flex items-center gap-1 rounded-full bg-accent px-2 py-0.5 text-xs font-medium text-accent-foreground",
    link && "hover:bg-primary hover:text-primary-foreground",
    className,
  );
  return link ? (
    <a href={`/lagforslag?amne=${topic}`} className={cls} title={label}>
      <Icon className="h-3 w-3" />
      {short}
    </a>
  ) : (
    <span className={cls} title={label}>
      <Icon className="h-3 w-3" />
      {short}
    </span>
  );
}
