import { formatAge, formatPrice, ItemTooltip, t, type ParsedItem } from "@augur/ui";
import type { TradeListing } from "../bridge";

/** Annonces affichées au plus (le site en lit 10). */
export const ANNONCES_AFFICHEES = 8;

/** « 1,5 div (≈ 300 ex) » : le prix du vendeur, et son équivalent en Exalted s'il est dans une autre devise. */
export function prixAnnonce(a: TradeListing): { prix: string; equivalent: string | null } {
  const prix = formatPrice(a.amount, a.currency);
  const equivalent = a.currency !== "exalted" && a.exalted !== null ? `≈ ${formatPrice(a.exalted, "exalted")}` : null;
  return { prix, equivalent };
}

/**
 * Détail de la cote seule (Alt+D sans Ctrl+C, demande de Max du 15/12/2026) : les annonces les
 * moins chères lues sur le trade (prix, niveau d'objet, qualité, corruption, âge, vendeur) et les
 * mods de l'objet coté.
 */
export function QuickPriceDetails({
  item,
  listings,
  now = new Date(),
}: {
  item: ParsedItem;
  listings: TradeListing[] | null;
  now?: Date;
}) {
  const lignes = (listings ?? []).slice(0, ANNONCES_AFFICHEES);
  return (
    <div className="augur-panel mt-1 w-[440px] p-3 text-xs">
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
                <th className="py-0.5 pl-3 text-left font-normal">{t("Vendeur")}</th>
              </tr>
            </thead>
            <tbody>
              {lignes.map((a, i) => {
                const { prix, equivalent } = prixAnnonce(a);
                return (
                  <tr key={i} className="border-t border-ink-700/60">
                    <td className="py-0.5">
                      <span className="font-semibold text-accent">{prix}</span>
                      {equivalent && <span className="ml-1 text-2xs text-text-subtle">{equivalent}</span>}
                      {a.corrupted && <span className="ml-1 text-2xs text-mod-corrupted">{t("corrompu")}</span>}
                    </td>
                    <td className="py-0.5 text-right text-text-muted">{a.ilvl ?? "–"}</td>
                    <td className="py-0.5 text-right text-text-muted">{a.quality !== null ? `${a.quality} %` : "–"}</td>
                    <td className="py-0.5 text-right text-text-subtle">{a.indexed ? formatAge(a.indexed, now) : "–"}</td>
                    <td className="max-w-[120px] truncate py-0.5 pl-3 text-text-muted" title={a.seller ?? undefined}>
                      {a.seller ?? "–"}
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </section>
      )}
      {item.mods.length > 0 && (
        <div className={lignes.length > 0 ? "mt-3" : undefined}>
          <h3 className="mb-1 text-2xs font-semibold uppercase tracking-wide text-text-subtle">{t("Objet coté")}</h3>
          <ItemTooltip item={item} withHeader={false} />
        </div>
      )}
    </div>
  );
}
