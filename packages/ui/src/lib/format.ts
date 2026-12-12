import { getLangue, locale, t } from "./i18n";
import { currencyShort } from "./labels";

const NNBSP = " ";

/** Formats de nombres de la langue de l'interface (« 1 234,5 » ou « 1,234.5 »). */
const formats = new Map<string, Record<"int" | "oneDecimal" | "compact" | "petit", Intl.NumberFormat>>();
function fmt() {
  const l = locale();
  let f = formats.get(l);
  if (!f) {
    f = {
      int: new Intl.NumberFormat(l, { maximumFractionDigits: 0 }),
      oneDecimal: new Intl.NumberFormat(l, { minimumFractionDigits: 1, maximumFractionDigits: 1 }),
      compact: new Intl.NumberFormat(l, { notation: "compact", maximumFractionDigits: 1 }),
      petit: new Intl.NumberFormat(l, { maximumSignificantDigits: 2 }),
    };
    formats.set(l, f);
  }
  return f;
}

/** Signe explicite : le signe porte l'information autant que la couleur. */
function sign(value: number): string {
  if (value > 0) return "+";
  if (value < 0) return "−"; // vrai signe moins, plus lisible que le tiret
  return "±";
}

/** « +12,4 % », « −3,0 % », « ±0,0 % ». */
export function formatSignedPercent(ratio: number): string {
  const pct = ratio * 100;
  const rounded = Math.round(pct * 10) / 10;
  return `${sign(rounded)}${fmt().oneDecimal.format(Math.abs(rounded))}${getLangue() === "en" ? "" : NNBSP}%`;
}

/** « 1 234 » ; au-delà de 100 000 : « 123,4 k ». */
export function formatNumber(value: number): string {
  if (Math.abs(value) >= 100_000) return fmt().compact.format(value);
  return fmt().int.format(value);
}

/** « +1 234 », « −56 ». */
export function formatSignedNumber(value: number): string {
  const rounded = Math.round(value);
  return `${sign(rounded)}${formatNumber(Math.abs(rounded))}`;
}

/** « 12 ex », « 1,5 div », « 0,012 ex » (petites valeurs : deux chiffres significatifs). */
export function formatPrice(value: number, currency: string): string {
  const f = fmt();
  const n = value > 0 && value < 0.1 ? f.petit : value < 10 && !Number.isInteger(value) ? f.oneDecimal : f.int;
  return `${n.format(value)}${NNBSP}${currencyShort(currency)}`;
}

/** Âge d'une observation : « à l'instant », « il y a 4 min », « il y a 2 h ». */
export function formatAge(observedAt: string, now: Date = new Date()): string {
  const ms = now.getTime() - new Date(observedAt).getTime();
  const minutes = Math.floor(ms / 60_000);
  if (minutes < 1) return t("à l'instant");
  if (minutes < 60) return t("il y a {n} min", { n: minutes });
  const hours = Math.floor(minutes / 60);
  if (hours < 48) return t("il y a {n} h", { n: hours });
  return t("il y a {n} j", { n: Math.floor(hours / 24) });
}

/** « 4 s », « 1 min 05 ». */
export function formatDuration(ms: number): string {
  const total = Math.max(0, Math.ceil(ms / 1000));
  if (total < 60) return `${total}${NNBSP}s`;
  const m = Math.floor(total / 60);
  const s = total % 60;
  return `${m}${NNBSP}min${NNBSP}${String(s).padStart(2, "0")}`;
}

/** « 58,1 » : une décimale. */
export function formatDecimal(value: number): string {
  return fmt().oneDecimal.format(value);
}
