import { cx, elementLabel, formatNumber, formatSignedNumber, formatSignedPercent, t } from "@augur/ui";
import { compareRows, rowBetter, type CompareEntry, type CompareRow } from "./compare";

const libelle = (row: CompareRow) => (row.stat === "dps" ? t("DPS") : row.stat === "ehp" ? t("EHP") : elementLabel(row.stat));

function valeur(row: CompareRow, v: number): string {
  return row.stat === "dps" || row.stat === "ehp" ? formatNumber(v) : `${formatNumber(v)} %`;
}

function ecart(row: CompareRow): string {
  const d = row.current - row.reference;
  if (row.stat === "dps" || row.stat === "ehp") {
    return row.reference > 0 ? formatSignedPercent(d / row.reference) : formatSignedNumber(d);
  }
  return formatSignedNumber(d);
}

/**
 * Sous l'objet copié : le même calcul, côte à côte avec un autre objet du même
 * emplacement (celui copié juste avant, ou la référence fixée par le joueur).
 */
export function ComparePanel({
  reference,
  current,
  locked,
  onLock,
  onUnlock,
}: {
  reference: CompareEntry | null;
  current: CompareEntry;
  /** La référence est fixée : chaque objet copié lui est comparé. */
  locked: CompareEntry | null;
  onLock: () => void;
  onUnlock: () => void;
}) {
  const rows = reference ? compareRows(reference.delta, current.delta) : [];
  const verrou = locked !== null && locked.key === current.key;
  return (
    <div className="mt-1 max-w-[360px] rounded-panel border border-ink-700 bg-ink-900 px-3 py-2 text-[11px]">
      {reference ? (
        <>
          <p className="mb-1 font-semibold text-text-primary">
            {locked && locked.key === reference.key ? t("Comparé à la référence") : t("Comparé à l'objet copié avant")}
          </p>
          <table className="w-full tabular-nums">
            <thead>
              <tr className="text-text-subtle">
                <th className="pr-2 text-left font-normal" />
                <th className="max-w-[90px] truncate px-1 text-right font-normal" title={reference.name}>
                  {reference.name}
                </th>
                <th className="max-w-[90px] truncate px-1 text-right font-normal" title={current.name}>
                  {current.name}
                </th>
                <th className="pl-1 text-right font-normal">{t("écart")}</th>
              </tr>
            </thead>
            <tbody>
              {rows.map((row) => {
                const better = rowBetter(row);
                return (
                  <tr key={row.stat}>
                    <td className="pr-2 text-text-muted">{libelle(row)}</td>
                    <td className="px-1 text-right text-text-muted">{valeur(row, row.reference)}</td>
                    <td className="px-1 text-right text-text-primary">{valeur(row, row.current)}</td>
                    <td
                      className={cx(
                        "pl-1 text-right font-semibold",
                        better === true ? "text-signal-gain" : better === false ? "text-signal-loss" : "text-text-subtle",
                      )}
                    >
                      {better === null ? "=" : ecart(row)}
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
          {rows.length === 2 && <p className="mt-0.5 text-text-subtle">{t("Mêmes résistances")}</p>}
        </>
      ) : (
        locked && (
          <p className="text-text-subtle">
            {t("Référence : {nom} (pas comparable : autre emplacement, compétence ou build)", { nom: locked.name })}
          </p>
        )
      )}
      <div className="mt-1 flex gap-3">
        {verrou ? (
          <span className="text-text-subtle">{t("Cet objet est la référence")}</span>
        ) : (
          <button type="button" onClick={onLock} className="text-accent hover:underline">
            {t("Comparer les suivants à cet objet")}
          </button>
        )}
        {locked && (
          <button type="button" onClick={onUnlock} className="text-text-subtle hover:text-text-muted">
            {t("retirer la référence")}
          </button>
        )}
      </div>
    </div>
  );
}
