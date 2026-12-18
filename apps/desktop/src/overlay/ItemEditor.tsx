import { cx, t } from "@augur/ui";
import { useState } from "react";
import { EDITION_AUGMENTS_MAX, type Edition, type Editable } from "../bridge";
import { ajouter, parGenre, qualiteSuivante, retirer } from "./edition";

/**
 * Éditeur de la cote (comme Exiled Exchange 2), sous les mods cherchés : ajouter des runes (Soul
 * Cores, Idols…) et changer la qualité, puis la cote est relancée avec l'objet modifié. Tout à la
 * souris : l'overlay ne prend pas le focus clavier.
 */
export function ItemEditor({
  editable,
  edition,
  busy,
  onChange,
}: {
  editable: Editable;
  edition: Edition;
  busy: boolean;
  onChange: (e: Edition) => void;
}) {
  const [liste, setListe] = useState(false);
  const qualite = edition.qualite ?? editable.qualite;
  const plein = edition.augments.length >= EDITION_AUGMENTS_MAX;
  if (!editable.qualiteModifiable && editable.augments.length === 0) return null;
  return (
    <div className="mt-2 border-t border-ink-700 pt-1 text-[12px]">
      <p className="mb-1 font-semibold text-text-muted">{t("Éditer l'objet avant la cote")}</p>
      {editable.qualiteModifiable && (
        <div className="flex items-center gap-1" onWheel={(e) => !busy && onChange(qualiteSuivante(edition, editable.qualite, e.deltaY < 0 ? 1 : -1))}>
          <span className={cx("flex-1", edition.qualite !== null ? "text-text-primary" : "text-text-subtle")}>
            {editable.catalyseur ? t("Qualité du catalyseur") : t("Qualité")}
          </span>
          <button type="button" disabled={busy} onClick={() => onChange(qualiteSuivante(edition, editable.qualite, -1))} className="px-1 text-text-subtle hover:text-text-primary">
            −
          </button>
          <span className="min-w-[3em] text-center tabular-nums text-text-muted">{qualite} %</span>
          <button type="button" disabled={busy} onClick={() => onChange(qualiteSuivante(edition, editable.qualite, 1))} className="px-1 text-text-subtle hover:text-text-primary">
            +
          </button>
        </div>
      )}
      {edition.augments.length > 0 && (
        <ul className="mt-1 flex flex-wrap gap-1">
          {edition.augments.map((nom, i) => (
            <li key={i}>
              <button
                type="button"
                disabled={busy}
                onClick={() => onChange(retirer(edition, i))}
                className="rounded-chip border border-accent px-1.5 py-0.5 text-[11px] text-accent hover:bg-ink-800"
                title={t("Retirer")}
              >
                {nom} ×
              </button>
            </li>
          ))}
        </ul>
      )}
      {editable.augments.length > 0 && (
        <button
          type="button"
          disabled={busy || plein}
          onClick={() => setListe(!liste)}
          className="mt-1 text-left text-accent hover:underline disabled:opacity-50"
        >
          {liste ? t("Fermer la liste des runes") : t("Ajouter une rune, un Soul Core ou une Idol")}
        </button>
      )}
      {liste && !plein && (
        <div className="mt-1 max-h-48 overflow-y-auto rounded border border-ink-700 p-1">
          {parGenre(editable.augments).map(([genre, augments]) => (
            <div key={genre} className="mb-1">
              <p className="text-[11px] font-semibold text-text-subtle">{genre}</p>
              {augments.map((a) => (
                <button
                  key={a.nom}
                  type="button"
                  disabled={busy}
                  onClick={() => {
                    onChange(ajouter(edition, a.nom));
                    setListe(false);
                  }}
                  className="block w-full rounded px-1 text-left hover:bg-ink-800"
                >
                  <span className="text-text-primary">{a.nom}</span>
                  <span className="text-text-subtle"> · {a.lignes.join(" · ")}</span>
                </button>
              ))}
            </div>
          ))}
        </div>
      )}
      <p className="mt-1 text-[11px] text-text-subtle">{t("La cote est relancée avec l'objet modifié (une recherche).")}</p>
    </div>
  );
}
