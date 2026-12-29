import { t } from "@augur/ui";
import { useEffect, useState } from "react";
import { commands, isAppError, type CraftProposal, type CraftProposalPoe1, type ForgePlanRequest, type ForgePoe1Request } from "../bridge";
import { formatCout, useAffichage } from "../index/devise";
import { formatPoe1, useAffichagePoe1 } from "../index/devisePoe1";
import { coursPoe1, coursPoe2 } from "../index/deviseBudget";
import { DeviseBudgetBoutons, useBudgetSaisi } from "../index/DeviseBudgetSelect";
import { formatChanceBudget } from "../index/forge";
import { formatGain, readBudget } from "../index/gap";

/** Dernier budget saisi dans l'overlay, par jeu (dans la monnaie des budgets choisie). */
const CLE_BUDGET = { poe1: "augur.craftBudgetPoe1", poe2: "augur.craftBudgetPoe2" } as const;

function budgetRetenu(game: Jeu): string {
  const defaut = game === "poe1" ? "100" : "50";
  try {
    return localStorage.getItem(CLE_BUDGET[game]) ?? defaut;
  } catch {
    return defaut;
  }
}

type Jeu = "poe1" | "poe2";
type Resultat = CraftProposal | CraftProposalPoe1;

const message = (err: unknown) => (isAppError(err) ? err.message : String(err));

/**
 * Overlay, sous « vers la cible » : crafts proposés depuis l'objet copié (Ctrl+Alt+C) vers l'objet de
 * la cible, pour un budget (PoE 1 : Chaos ou Divine ; PoE 2 : Exalted, Chaos ou Divine). « Suivre »
 * lance le plan dans la Forge : la copie suivante de l'objet affiche l'étape conseillée et le bilan
 * de l'essai (essais enchaînés).
 */
export function CraftProposalPanel({ game, reset }: { game: Jeu; reset: unknown }) {
  const { affichage } = useAffichagePoe1();
  const { affichage: affichagePoe2 } = useAffichage();
  const monnaie = useBudgetSaisi(
    game,
    game === "poe1" ? coursPoe1(affichage) : coursPoe2(affichagePoe2),
    game === "poe1" ? affichage.devise : undefined,
  );
  const [ouvert, setOuvert] = useState(false);
  const [saisie, setSaisie] = useState(() => budgetRetenu(game));
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [info, setInfo] = useState<string | null>(null);
  const [result, setResult] = useState<Resultat | null>(null);
  const cout = (v: number | null | undefined) => (game === "poe1" ? formatPoe1(v, affichage) : formatCout(v, affichagePoe2));

  // Nouvel objet copié : on repart de zéro.
  useEffect(() => {
    setOuvert(false);
    setResult(null);
    setError(null);
    setInfo(null);
  }, [reset]);

  const budget = monnaie.versCalcul(readBudget(saisie));

  async function proposer() {
    if (budget === null) return;
    try {
      localStorage.setItem(CLE_BUDGET[game], saisie);
    } catch {
      // Stockage indisponible : le budget vaut pour cette fois.
    }
    setBusy(true);
    setError(null);
    setInfo(null);
    setResult(null);
    try {
      setResult(
        game === "poe1"
          ? await commands.proposeCraftCopiedPoe1(budget)
          : await commands.proposeCraftCopied(budget),
      );
    } catch (err) {
      setError(message(err));
    } finally {
      setBusy(false);
    }
  }

  async function suivre(demande: ForgePlanRequest | ForgePoe1Request) {
    setError(null);
    try {
      if (game === "poe1") await commands.followProposedCraftPoe1(demande as ForgePoe1Request);
      else await commands.followProposedCraft(demande as ForgePlanRequest);
      setResult(null);
      setInfo(t("Plan suivi : fais l'étape, puis recopie l'objet (Ctrl+Alt+C) pour la suivante."));
    } catch (err) {
      setError(message(err));
    }
  }

  if (!ouvert) {
    return (
      <button type="button" onClick={() => setOuvert(true)} className="mt-1 text-[11px] text-accent hover:underline">
        {t("Crafts proposés selon budget")}
      </button>
    );
  }

  return (
    <div className="mt-1 max-w-[360px] space-y-1.5 rounded-panel border border-ink-700 bg-ink-900 px-3 py-2 text-[11px]">
      <div className="flex items-center gap-1.5">
        <span className="font-semibold text-text-primary">{t("Budget")}</span>
        <input
          inputMode="decimal"
          value={saisie}
          onChange={(e) => setSaisie(e.target.value)}
          onKeyDown={(e) => e.key === "Enter" && void proposer()}
          aria-label={t("Budget")}
          className="w-16 rounded-chip border border-ink-700 bg-ink-950 px-1.5 py-0.5 text-text-primary"
        />
        <DeviseBudgetBoutons b={monnaie} />
        <button
          type="button"
          onClick={() => void proposer()}
          disabled={busy || budget === null}
          className="rounded-chip bg-accent px-2 py-0.5 font-semibold text-accent-ink hover:bg-accent-strong disabled:opacity-50"
        >
          {busy ? t("Calcul…") : t("Proposer")}
        </button>
      </div>
      {error && <p className="text-signal-loss">{error}</p>}
      {info && <p className="text-signal-gain">{info}</p>}
      {result &&
        (result.crafts.length === 0 ? (
          <p className="text-signal-warn">
            {t("Aucun craft n'a une chance sur deux de finir avec ce budget.")}
            {result.moinsCher !== null && ` ${t("Le moins cher demande environ {cout}.", { cout: cout(result.moinsCher) })}`}
          </p>
        ) : (
          <ol className="space-y-1.5">
            {result.crafts.map((c, i) => (
              <li key={i} className="space-y-0.5 border-t border-ink-800 pt-1 first:border-t-0 first:pt-0">
                {c.mods.map((m) => (
                  <p key={m.cible} className="text-text-primary">
                    {m.remplace
                      ? t("{actuel} → {minimum} ou mieux", { actuel: m.remplace, minimum: m.minimum })
                      : t("Ajouter {minimum} ou mieux", { minimum: m.minimum })}
                  </p>
                ))}
                <p className="text-text-muted">
                  {t("Coût moyen {cout}", { cout: cout(c.coutMoyen) })}
                  {c.chanceBudget !== null && ` · ${t("{chance} de finir dans le budget", { chance: formatChanceBudget(c.chanceBudget) })}`}
                  {" · "}
                  <span className="font-semibold text-signal-gain">{t("Gain {gain}", { gain: formatGain(c.gain) })}</span>
                </p>
                {c.peutAbimer && (
                  <p className="text-signal-warn">{t("Le plan peut retirer des mods de l'objet ou repartir d'une base neuve s'il rate.")}</p>
                )}
                <button type="button" onClick={() => void suivre(c.demande)} className="text-accent hover:underline">
                  {c.premiereEtape ? t("Suivre : {etape}", { etape: c.premiereEtape }) : t("Suivre dans la Forge")}
                </button>
              </li>
            ))}
          </ol>
        ))}
      {result && "gainInconnu" in result && result.gainInconnu && <p className="text-text-subtle">{t("Path of Building n'a pas pu essayer certains objets : leur gain est compté nul.")}</p>}
    </div>
  );
}
