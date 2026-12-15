import { cx, formatAge, formatPrice, ItemTooltip, t, tn, type ParsedItem } from "@augur/ui";
import type { TradeListing } from "../bridge";

/** Annonces affichées au plus (le site en lit 10). */
export const ANNONCES_AFFICHEES = 8;

/** « 1,5 div (≈ 300 ex) » : le prix du vendeur, et son équivalent en Exalted s'il est dans une autre devise. */
export function prixAnnonce(a: TradeListing): { prix: string; equivalent: string | null } {
  const prix = formatPrice(a.amount, a.currency);
  const equivalent = a.currency !== "exalted" && a.exalted !== null ? `≈ ${formatPrice(a.exalted, "exalted")}` : null;
  return { prix, equivalent };
}

/** Mods que le panneau des mods cherchés ne montre pas : implicites, enchantements, runes. */
export function modsHorsRecherche(item: ParsedItem): ParsedItem {
  return { ...item, mods: item.mods.filter((m) => m.kind === "implicit" || m.kind === "enchant" || m.kind === "rune") };
}

/**
 * Détail de la cote seule (Alt+D sans Ctrl+C, demandes de Max du 15/12/2026) : prix conseillé
 * pour vendre vite, annonces les moins chères lues sur le trade (prix, niveau d'objet, qualité,
 * corruption, âge, type de vente, vendeur) et mods de l'objet que le panneau des mods ne montre
 * pas. Un échange en personne de plus de 24 h est grisé ; un clic sur une annonce en personne
 * copie le message à envoyer au vendeur.
 */
export function QuickPriceDetails({
  item,
  listings,
  sellFast,
  currency,
  staleExcluded = 0,
  onCopyWhisper,
  now = new Date(),
}: {
  item: ParsedItem;
  listings: TradeListing[] | null;
  /** Prix conseillé pour vendre vite, dans `currency`. */
  sellFast?: number | null;
  currency?: string;
  staleExcluded?: number;
  onCopyWhisper?: (whisper: string) => void;
  now?: Date;
}) {
  const lignes = (listings ?? []).slice(0, ANNONCES_AFFICHEES);
  const autres = modsHorsRecherche(item);
  return (
    <div className="augur-panel mt-1 w-[480px] p-3 text-xs">
      {sellFast != null && currency && (
        <p className="mb-2 text-text-muted">
          {t("Pour vendre vite : {prix}", { prix: formatPrice(sellFast, currency) })}
          <span className="ml-1 text-2xs text-text-subtle">{t("(juste sous les annonces les moins chères)")}</span>
        </p>
      )}
      {lignes.length > 0 && (
        <section aria-label={t("Annonces les moins chères")}>
          <h3 className="mb-1 text-2xs font-semibold uppercase tracking-wide text-text-subtle">{t("Annonces les moins chères")}</h3>
          <table className="w-full border-collapse tabular-nums">
            <thead>
              <tr className="text-left text-2xs text-text-subtle">
                <th className="py-0.5 font-normal">{t("Prix")}</th>
                <th className="py-0.5 text-right font-normal">{t("Niv.")}</th>
                <th className="py-0.5 text-right font-normal">{t("Qualité")}</th>
                <th className="py-0.5 text-right font-normal">{t("En ligne")}</th>
                <th className="py-0.5 pl-3 text-left font-normal">{t("Vente")}</th>
                <th className="py-0.5 pl-3 text-left font-normal">{t("Vendeur")}</th>
              </tr>
            </thead>
            <tbody>
              {lignes.map((a, i) => {
                const { prix, equivalent } = prixAnnonce(a);
                const whisper = !a.instant && a.whisper ? a.whisper : null;
                return (
                  <tr
                    key={i}
                    onClick={whisper && onCopyWhisper ? () => onCopyWhisper(whisper) : undefined}
                    title={
                      a.stale
                        ? t("En ligne depuis plus de 24 h : souvent oubliée par son vendeur.")
                        : whisper
                          ? t("Clic : copier le message à envoyer au vendeur")
                          : undefined
                    }
                    className={cx(
                      "border-t border-ink-700/60",
                      a.stale && "opacity-45",
                      whisper && onCopyWhisper && "cursor-pointer hover:bg-ink-800",
                    )}
                  >
                    <td className="py-0.5">
                      <span className="font-semibold text-accent">{prix}</span>
                      {equivalent && <span className="ml-1 text-2xs text-text-subtle">{equivalent}</span>}
                      {a.corrupted && <span className="ml-1 text-2xs text-mod-corrupted">{t("corrompu")}</span>}
                    </td>
                    <td className="py-0.5 text-right text-text-muted">{a.ilvl ?? "–"}</td>
                    <td className="py-0.5 text-right text-text-muted">{a.quality !== null ? `${a.quality} %` : "–"}</td>
                    <td className="py-0.5 text-right text-text-subtle">{a.indexed ? formatAge(a.indexed, now) : "–"}</td>
                    <td className="py-0.5 pl-3 text-text-muted">{a.instant === undefined ? "–" : a.instant ? "Instant" : t("En personne")}</td>
                    <td className="max-w-[120px] truncate py-0.5 pl-3 text-text-muted" title={a.seller ?? undefined}>
                      {a.seller ?? "–"}
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
          {staleExcluded > 0 && (
            <p className="mt-1 text-2xs text-text-subtle">
              {tn(
                staleExcluded,
                "{n} annonce en personne de plus de 24 h écartée du prix.",
                "{n} annonces en personne de plus de 24 h écartées du prix.",
              )}
            </p>
          )}
        </section>
      )}
      {autres.mods.length > 0 && (
        <div className={lignes.length > 0 ? "mt-3" : undefined}>
          <h3 className="mb-1 text-2xs font-semibold uppercase tracking-wide text-text-subtle">{t("Implicites et runes")}</h3>
          <ItemTooltip item={autres} withHeader={false} />
        </div>
      )}
    </div>
  );
}
