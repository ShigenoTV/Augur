import { t } from "@augur/ui";
import { useId, useMemo, useState } from "react";
import { chercherBases, nomClasse } from "./forge";

type BaseCherchee = { id: string; nom: string; classe: string; niveauDrop: number };

/**
 * Barre de recherche de l'objet (Forge PoE 2 et PoE 1) : taper une partie du nom d'une base ou de
 * son type (ex. « cuffs », « sceptre », « vaal regalia ») et la choisir, sans passer par les deux
 * listes « Type d'objet » puis « Base ». Flèches + Entrée au clavier, Échap pour effacer.
 */
export function RechercheBase<B extends BaseCherchee>({
  bases,
  onChoisir,
  libelle,
  className,
}: {
  bases: B[];
  onChoisir: (b: B) => void;
  /** Libellé d'une base dans la liste (par défaut « nom (niv. n) »). */
  libelle?: (b: B) => string;
  className: string;
}) {
  const [requete, setRequete] = useState("");
  const [ouverte, setOuverte] = useState(false);
  const [actif, setActif] = useState(0);
  const liste = useId();
  const resultats = useMemo(() => chercherBases(bases, requete), [bases, requete]);
  const visible = ouverte && requete.trim() !== "";

  const choisir = (b: B) => {
    onChoisir(b);
    setRequete("");
    setOuverte(false);
    setActif(0);
  };

  return (
    <label className="relative flex flex-col gap-1 text-xs text-text-subtle">
      {t("Rechercher l'objet")}
      <input
        type="search"
        value={requete}
        role="combobox"
        aria-expanded={visible}
        aria-controls={liste}
        aria-autocomplete="list"
        aria-activedescendant={visible && resultats[actif] ? `${liste}-${actif}` : undefined}
        placeholder={t("ex. cuffs, sceptre…")}
        onChange={(e) => {
          setRequete(e.target.value);
          setOuverte(true);
          setActif(0);
        }}
        onFocus={() => setOuverte(true)}
        // laisse le temps au clic sur un résultat d'arriver
        onBlur={() => setTimeout(() => setOuverte(false), 150)}
        onKeyDown={(e) => {
          if (e.key === "Escape") {
            setRequete("");
            setOuverte(false);
          } else if (e.key === "ArrowDown") {
            e.preventDefault();
            setOuverte(true);
            setActif((i) => Math.min(i + 1, Math.max(0, resultats.length - 1)));
          } else if (e.key === "ArrowUp") {
            e.preventDefault();
            setActif((i) => Math.max(0, i - 1));
          } else if (e.key === "Enter" && visible && resultats[actif]) {
            e.preventDefault();
            choisir(resultats[actif]!);
          }
        }}
        className={className}
      />
      {visible && (
        <ul
          id={liste}
          role="listbox"
          className="absolute top-full left-0 z-20 mt-1 max-h-72 w-80 overflow-y-auto rounded-chip border border-ink-700 bg-ink-900 py-1 shadow-lg"
        >
          {resultats.length === 0 ? (
            <li className="px-2 py-1 text-text-subtle">{t("Aucun objet trouvé")}</li>
          ) : (
            resultats.map((b, i) => (
              <li
                key={b.id}
                id={`${liste}-${i}`}
                role="option"
                aria-selected={i === actif}
                onMouseDown={(e) => {
                  e.preventDefault();
                  choisir(b);
                }}
                onMouseEnter={() => setActif(i)}
                className={`flex cursor-pointer items-baseline justify-between gap-2 px-2 py-1 ${i === actif ? "bg-ink-800 text-text-primary" : "text-text-muted"}`}
              >
                <span className="truncate">
                  {libelle ? libelle(b) : `${b.nom} ${t("(niv. {n})", { n: b.niveauDrop })}`}
                </span>
                <span className="shrink-0 text-[11px] text-text-subtle">{nomClasse(b.classe)}</span>
              </li>
            ))
          )}
        </ul>
      )}
    </label>
  );
}
