/**
 * Mode « Je n'ai que… » de la Forge (PoE 2 et PoE 1) : le joueur indique les monnaies qu'il possède,
 * la Forge cherche la méthode qui a la meilleure chance de finir l'objet avec elles, sans rien racheter.
 * Saisie du stock (gardée en local) et bilan du plan face au stock.
 */
import { locale, t, tn } from "@augur/ui";
import { useState } from "react";
import type { ForgeStockReport } from "../bridge";

const input =
  "rounded-chip border border-ink-700 bg-ink-950 px-2 py-1 text-xs text-text-primary placeholder:text-text-subtle";

export type Stock = Record<string, number>;
export type ArticleStock = { id: string; nom: string };

/** Stock gardé en local (par jeu), sans les quantités nulles. */
export function lireStock(cle: string): Stock {
  try {
    const brut = JSON.parse(localStorage.getItem(cle) ?? "{}") as unknown;
    if (!brut || typeof brut !== "object") return {};
    return nettoyerStock(brut as Record<string, unknown>);
  } catch {
    return {};
  }
}

export function garderStock(cle: string, stock: Stock) {
  try {
    localStorage.setItem(cle, JSON.stringify(stock));
  } catch {
    // Stockage indisponible : la saisie vaut pour cette session seulement.
  }
}

/** Quantités entières positives seulement (une case vide ou à 0 n'est pas envoyée). */
export function nettoyerStock(brut: Record<string, unknown>): Stock {
  const out: Stock = {};
  for (const [id, v] of Object.entries(brut)) {
    const n = typeof v === "number" ? v : Number(v);
    if (Number.isFinite(n) && n > 0) out[id] = Math.floor(n);
  }
  return out;
}

/** Lit une quantité saisie : entier ≥ 0, vide = rien. */
export function lireQuantite(texte: string): number | null {
  const s = texte.trim().replace(/\s/g, "");
  if (s === "") return null;
  const n = Number(s.replace(",", "."));
  return Number.isFinite(n) && n >= 0 ? Math.floor(n) : null;
}

/** Stock à envoyer pour un calcul : seulement en mode « Je n'ai que… », sans clé vide. */
export function stockDemande(actif: boolean, stock: Stock): Stock | null {
  return actif ? nettoyerStock(stock) : null;
}

/**
 * Saisie du stock : interrupteur du mode, puis une case par monnaie. Les articles « courants » sont
 * toujours montrés ; les autres apparaissent au filtre, ou dès qu'ils ont une quantité.
 */
export function StockSaisie({
  actif,
  onActif,
  stock,
  onStock,
  articles,
  courants,
  base,
  note,
}: {
  actif: boolean;
  onActif: (v: boolean) => void;
  stock: Stock;
  onStock: (s: Stock) => void;
  articles: ArticleStock[];
  /** Identifiants montrés sans filtre. */
  courants: string[];
  /** Identifiant des bases neuves en réserve (PoE 2) ; absent : bases non comptées. */
  base?: string;
  note: string;
}) {
  const [filtre, setFiltre] = useState("");
  const f = filtre.trim().toLowerCase();
  const visibles = articles.filter((a) =>
    f ? a.nom.toLowerCase().includes(f) : courants.includes(a.id) || (stock[a.id] ?? 0) > 0,
  );
  const saisir = (id: string, texte: string) => {
    const q = lireQuantite(texte);
    const s = { ...stock };
    if (q === null || q === 0) delete s[id];
    else s[id] = q;
    onStock(s);
  };
  const n = Object.keys(stock).filter((id) => id !== base).length;
  return (
    <div className="space-y-2 rounded-panel border border-ink-700 bg-ink-950 px-3 py-2 text-xs">
      <label className="flex items-center gap-2 text-text-primary">
        <input
          type="checkbox"
          checked={actif}
          onChange={(e) => onActif(e.target.checked)}
          className="accent-[var(--color-accent)]"
        />
        <span className="font-medium">{t("Je n'ai que… (crafter avec mes monnaies)")}</span>
        {actif && (
          <span className="text-text-subtle">
            {tn(n, "{n} monnaie indiquée", "{n} monnaies indiquées")}
          </span>
        )}
      </label>
      {actif && (
        <>
          <p className="text-text-subtle">{note}</p>
          <div className="flex flex-wrap items-center gap-3">
            <input
              value={filtre}
              onChange={(e) => setFiltre(e.target.value)}
              placeholder={t("Chercher une monnaie, un Omen, une Essence…")}
              className={`${input} w-72`}
              aria-label={t("Chercher une monnaie")}
            />
            {base && (
              <label className="flex items-center gap-2 text-text-subtle">
                {t("Bases neuves en réserve")}
                <input
                  value={stock[base] != null ? String(stock[base]) : ""}
                  onChange={(e) => {
                    const q = lireQuantite(e.target.value);
                    const s = { ...stock };
                    if (q === null) delete s[base];
                    else s[base] = q;
                    onStock(s);
                  }}
                  placeholder={t("au besoin")}
                  inputMode="numeric"
                  className={`${input} w-20`}
                  aria-label={t("Bases neuves en réserve")}
                />
              </label>
            )}
            {n > 0 && (
              <button
                type="button"
                onClick={() => onStock(base && stock[base] != null ? { [base]: stock[base] } : {})}
                className="text-text-subtle underline hover:text-text-primary"
              >
                {t("Tout remettre à zéro")}
              </button>
            )}
          </div>
          <div className="grid grid-cols-3 gap-x-4 gap-y-1">
            {visibles.map((a) => (
              <label key={a.id} className="flex items-center justify-between gap-2">
                <span className="truncate text-text-muted" title={a.nom}>
                  {a.nom}
                </span>
                <input
                  value={stock[a.id] != null ? String(stock[a.id]) : ""}
                  onChange={(e) => saisir(a.id, e.target.value)}
                  placeholder="0"
                  inputMode="numeric"
                  className={`${input} w-20 text-right font-mono`}
                  aria-label={t("Quantité de {nom}", { nom: a.nom })}
                />
              </label>
            ))}
          </div>
          {visibles.length === 0 && (
            <p className="text-text-subtle">{t("Aucune monnaie ne correspond.")}</p>
          )}
        </>
      )}
    </div>
  );
}

/** Pourcentage arrondi (« 87 % », « < 1 % », « > 99 % »). */
export function formatPart(p: number): string {
  if (p <= 0) return "0 %";
  if (p >= 1) return "100 %";
  if (p < 0.01) return "< 1 %";
  if (p > 0.99) return "> 99 %";
  return `${Math.round(p * 100)} %`;
}

/** Bilan du plan face au stock : chance de finir, puis ce que le plan consomme de chaque monnaie. */
export function BilanStockVue({ bilan, nom = (_id, n) => n }: {
  bilan: ForgeStockReport;
  /** Nom affiché d'une ressource (traduction des libellés Augur). */
  nom?: (id: string, nom: string) => string;
}) {
  const ton =
    bilan.chance >= 0.9 ? "text-signal-gain" : bilan.chance >= 0.5 ? "text-accent" : "text-signal-warn";
  const manquent = bilan.lignes.filter((l) => l.stock != null && l.p90 > l.stock);
  return (
    <div className="space-y-2 rounded-panel border border-ink-700 bg-ink-950 px-3 py-2 text-xs">
      <div className="flex flex-wrap items-baseline gap-x-3">
        <span className="text-text-subtle">{t("Avec ce que tu as")}</span>
        <span className={`font-mono text-lg ${ton}`}>{formatPart(bilan.chance)}</span>
        <span className="text-text-subtle">
          {t("de finir l'objet sans rien racheter ({n} crafts simulés, meilleur de {p} plans comparés).", {
            n: bilan.essais.toLocaleString(locale()),
            p: bilan.plansCompares,
          })}
        </span>
      </div>
      {bilan.lignes.length > 0 && (
        <table className="w-full max-w-2xl">
          <thead className="text-left text-text-subtle">
            <tr>
              <th className="font-normal">{t("Monnaie")}</th>
              <th className="font-normal text-right">{t("Tu as")}</th>
              <th className="font-normal text-right">{t("En moyenne")}</th>
              <th className="font-normal text-right">{t("9 fois sur 10")}</th>
              <th className="font-normal text-right">{t("Manque")}</th>
            </tr>
          </thead>
          <tbody>
            {bilan.lignes.map((l) => (
              <tr key={l.id}>
                <td className="py-0.5 pr-3 text-text-primary">{nom(l.id, l.nom)}</td>
                <td className="pr-3 text-right font-mono">{l.stock != null ? l.stock : t("au besoin")}</td>
                <td className="pr-3 text-right font-mono">{l.moyenne.toLocaleString(locale(), { maximumFractionDigits: 1 })}</td>
                <td className="pr-3 text-right font-mono">{l.p90}</td>
                <td className={`text-right font-mono ${l.manque > 0.1 ? "text-signal-warn" : "text-text-muted"}`}>
                  {l.stock != null ? formatPart(l.manque) : "–"}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
      {manquent.length > 0 && (
        <p className="text-text-subtle">
          {t("Pour finir 9 fois sur 10, il te faudrait : {liste}.", {
            liste: manquent.map((l) => `${l.p90} ${nom(l.id, l.nom)}`).join(", "),
          })}
        </p>
      )}
      {bilan.ecartees.length > 0 && (
        <p className="text-text-subtle">
          {t("Mises de côté (trop justes, un plan sans elles finit plus souvent) : {liste}.", {
            liste: bilan.ecartees.join(", "),
          })}
        </p>
      )}
      {bilan.inutilisees.length > 0 && (
        <p className="text-text-subtle">
          {t("Non utilisées par ce plan : {liste}.", { liste: bilan.inutilisees.join(", ") })}
        </p>
      )}
    </div>
  );
}
