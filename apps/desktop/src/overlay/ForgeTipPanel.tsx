import { Kbd, StatePanel, t } from "@augur/ui";
import type { AppError } from "@augur/ui";
import type { ForgeTip } from "../bridge";
import { formatCout, useAffichage } from "../index/devise";
import { cleBilan, EssaiBilan } from "./EssaiBilan";
import { decrireEtat, formatCount, formatPercent, libelleCourt, texteFlux } from "../index/forge";

export type ForgeView = { status: "tip"; tip: ForgeTip } | { status: "error"; error: AppError };

function Shell({
  children,
  onClose,
  fermer,
  pied,
}: {
  children: React.ReactNode;
  onClose?: () => void;
  fermer: string;
  pied?: React.ReactNode;
}) {
  return (
    <div
      className="augur-panel w-[360px] p-3.5 text-text-primary motion-safe:animate-[augur-enter_120ms_var(--ease-out-quick)]"
      style={{ zoom: "var(--augur-scale)" }}
    >
      <p className="mb-2 text-2xs font-semibold uppercase tracking-wider text-accent">
        Forge
      </p>
      {children}
      <footer className="mt-3 flex items-center justify-between gap-2 border-t border-ink-700 pt-2 text-2xs text-text-subtle">
        <button type="button" onClick={onClose} className="flex items-center gap-1 hover:text-text-muted">
          <Kbd>{fermer}</Kbd> {t("fermer")}
        </button>
        <span>{t("Plan suivi depuis la fenêtre Augur")}</span>
        {pied}
      </footer>
    </div>
  );
}

/** Prochaine étape du plan Forge pour l'objet copié en jeu (Ctrl+Alt+C). */
export function ForgeTipPanel({
  view,
  onClose,
  fermer = "Échap",
  pied,
}: {
  view: ForgeView;
  onClose?: () => void;
  /** Raccourci de fermeture choisi dans Réglages, déjà au format affiché. */
  fermer?: string;
  /** Contrôle ajouté au pied (épinglage de l'overlay). */
  pied?: React.ReactNode;
}) {
  // Même monnaie d'affichage que la fenêtre principale (stockage local partagé).
  const { affichage } = useAffichage();
  const cout = (v: number | null | undefined) => formatCout(v, affichage);
  if (view.status === "error") {
    return (
      <Shell onClose={onClose} fermer={fermer} pied={pied}>
        <StatePanel icon="alert" title={t("Objet non suivi")} variant="warn">
          {t(view.error.message)}
        </StatePanel>
      </Shell>
    );
  }
  const { tip } = view;
  const { conseil } = tip;
  const labels = tip.labels.map(libelleCourt);
  const action = conseil.action;
  return (
    <Shell onClose={onClose} fermer={fermer} pied={pied}>
      {tip.enchainement && <EssaiBilan key={cleBilan(tip.enchainement)} enchainement={tip.enchainement} cout={cout} />}
      <p className="text-sm font-semibold">{tip.baseNom}</p>
      <p className="text-2xs text-text-subtle">{decrireEtat(conseil.state, labels)}</p>
      <ul className="mt-2 space-y-0.5 text-2xs">
        {tip.mods.map((m, i) => (
          <li
            key={i}
            className={
              m.voulu !== null ? "text-signal-gain" : m.tierTropBas ? "text-signal-warn" : "text-text-muted"
            }
          >
            {m.voulu !== null ? "✓ " : m.tierTropBas ? "▼ " : "· "}
            {m.texte}
            {m.fracture && <span className="text-text-subtle"> {t("(fracturé)")}</span>}
            {!m.reconnu && (
              <span className="text-text-subtle">
                {" "}
                {m.sansPoids
                  ? t("(mod sans probabilité connue : compté comme mauvais mod)")
                  : t("(non reconnu : compté comme mauvais mod)")}
              </span>
            )}
          </li>
        ))}
      </ul>
      <div className="augur-divider my-3" />
      {conseil.goalReached && tip.finition ? (
        <div>
          <p className="text-2xs text-text-subtle">{t("Dernière étape")}</p>
          <p className="text-lg font-semibold text-accent">{texteFlux(tip.finition)}</p>
          <p className="text-2xs text-text-subtle">
            {t("{montant}, une seule fois", { montant: cout(tip.finition.cost) })}
          </p>
          {tip.fluxAuHasard && (
            <StatePanel icon="alert" title={t("Flux au hasard")} variant="warn">
              {t("Une autre résistance que ce Flux sait convertir est sur l'objet : il convertira l'une des deux au hasard.")}
            </StatePanel>
          )}
        </div>
      ) : conseil.goalReached ? (
        <StatePanel icon="check" title={t("Objectif atteint")} variant="info">
          {t("Tous les affixes voulus sont sur l'objet. Plus rien à dépenser.")}
        </StatePanel>
      ) : action ? (
        <div>
          <p className="text-2xs text-text-subtle">{t("Prochaine étape")}</p>
          <p className="text-lg font-semibold text-accent">
            {action.isAbandon ? t("Repartir d'une base neuve") : t(action.label)}
          </p>
          <p className="text-2xs text-text-subtle">
            {action.isAbandon ? t("Objet à revendre ou à jeter") : t("{montant} par essai", { montant: cout(action.unitCost) })}
            {conseil.repeat && conseil.repeat.expectedAttempts > 1.05
              ? ` · ${t("~{n} essais attendus", { n: formatCount(conseil.repeat.expectedAttempts) })}`
              : ""}
            {` · ${t("reste {reste} (plan entier : {total})", { reste: cout(conseil.costToGo), total: cout(tip.coutPlan) })}`}
          </p>
          {conseil.outcomes.length > 0 && (
            <ul className="mt-2 space-y-0.5 text-2xs">
              <li className="text-text-subtle">{t("Résultats possibles du prochain essai :")}</li>
              {conseil.outcomes.slice(0, 4).map((o, i) => (
                <li key={i} className="flex justify-between gap-2">
                  <span className={o.label.startsWith("Touche") ? "text-signal-gain" : "text-text-muted"}>
                    {libelleCourt(o.label)}
                  </span>
                  <span className="font-mono text-text-subtle">{formatPercent(o.probability)}</span>
                </li>
              ))}
            </ul>
          )}
        </div>
      ) : (
        <StatePanel icon="alert" title={t("Pas d'étape")} variant="warn">
          {t("Le plan ne prévoit rien dans cet état.")}
        </StatePanel>
      )}
      {tip.ilvlObjet !== null && tip.ilvlObjet < tip.ilvlPlan && (
        <p className="mt-2 text-2xs text-signal-warn">
          {t("Niveau d'objet {objet} sous celui du plan ({plan}) : des paliers manquent, refais le plan.", { objet: tip.ilvlObjet, plan: tip.ilvlPlan })}
        </p>
      )}
    </Shell>
  );
}
