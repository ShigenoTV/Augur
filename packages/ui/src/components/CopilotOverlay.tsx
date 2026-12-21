import { useEffect, useState } from "react";
import type { CopilotView, FeatureFlags } from "../types";
import { cx } from "../lib/cx";
import { t } from "../lib/i18n";
import { DeltaPanel } from "./DeltaPanel";
import { Icon } from "./Icon";
import { ItemHeader, ItemTooltip } from "./ItemTooltip";
import { PriceTag, Shimmer } from "./PriceTag";
import { Kbd, StatePanel } from "./StatePanel";
import { SupportBadge } from "./SupportBadge";

export interface CopilotOverlayProps {
  state: CopilotView;
  flags?: FeatureFlags;
  /** Taux de conversion pour « DPS par exalt » quand le prix est en divines. */
  exaltedPerDivine?: number;
  /** Raccourcis affichés en pied (doivent refléter les réglages). */
  hotkeys?: { close: string; upgradeSearch: string; priceCheck?: string };
  /** Horloge injectable pour des captures déterministes. */
  now?: Date;
  onClose?: () => void;
  onUpgradeSearch?: () => void;
  /**
   * Version compacte (Réglages) : verdict, gain principal, prix et alertes ;
   * le bouton « détails » déplie la vue complète pour l'objet affiché.
   */
  compact?: boolean;
  /** Contrôle ajouté au pied (bouton d'épinglage de l'overlay). */
  footerExtra?: React.ReactNode;
  /** Cote trade de l'unique ou du rare affiché (sur raccourci). */
  onPriceCheck?: () => void;
  /**
   * Sous le prix, dans le même bloc : le détail de la cote (lien vers le trade,
   * annonces les moins chères, messages). La colonne principale s'élargit.
   */
  details?: React.ReactNode;
  /** Colonne de droite du même bloc (mods cherchés de la cote Alt+D). */
  aside?: React.ReactNode;
  className?: string;
}

const defaultHotkeys = { close: "Échap", upgradeSearch: "Alt+U" };

/** Équipement de toute rareté (et Wombgifts) : coté sur le trade à la demande. */
function tradable(state: CopilotView): boolean {
  if (state.status !== "ready" && state.status !== "noCharacter") return false;
  const r = state.item.rarity;
  const wombgift = state.item.itemClass === "Wombgifts" || state.item.baseType.endsWith(" Wombgift");
  // Monnaie que le marché ne cote pas : le trade en secours.
  const secours = r === "currency" && state.pricing === "unpriced";
  return r === "unique" || r === "rare" || r === "magic" || r === "normal" || wombgift || secours;
}

function Shell({
  children,
  footer,
  compact,
  wide,
  aside,
  className,
}: {
  children: React.ReactNode;
  footer: React.ReactNode;
  compact?: boolean;
  wide?: boolean;
  aside?: React.ReactNode;
  className?: string;
}) {
  // Un seul bloc : la colonne de l'objet (prix, annonces) et, à droite, les mods
  // cherchés, avec un pied commun. Se déplace et s'épingle d'un tenant.
  const largeur = wide ? "w-[480px]" : compact ? "w-[280px]" : "w-[360px]";
  return (
    <div
      className={cx(
        "augur-panel text-text-primary motion-safe:animate-[augur-enter_120ms_var(--ease-out-quick)]",
        compact ? "p-2.5" : "p-3.5",
        !aside && largeur,
        className,
      )}
      style={{ zoom: "var(--augur-scale)" }}
    >
      {aside ? (
        <div className="flex items-stretch gap-3">
          <div className={cx("shrink-0", largeur)}>{children}</div>
          <div className="w-[340px] shrink-0 border-l border-ink-700 pl-3">{aside}</div>
        </div>
      ) : (
        children
      )}
      {footer}
    </div>
  );
}

/**
 * Vue principale d'Upgrade Copilot. Affichée près du curseur après un Ctrl+C
 * sur un objet en jeu ; chaque état du contrat a un rendu dédié.
 */
export function CopilotOverlay({
  state,
  flags,
  exaltedPerDivine,
  hotkeys = defaultHotkeys,
  now,
  onClose,
  onUpgradeSearch,
  compact: compactSetting = false,
  footerExtra,
  onPriceCheck,
  details,
  aside,
  className,
}: CopilotOverlayProps) {
  const [showMods, setShowMods] = useState(false);
  // « détails » en mode compact : vaut pour l'objet affiché seulement.
  const [expanded, setExpanded] = useState(false);
  const shownItem = "item" in state ? state.item : undefined;
  useEffect(() => setExpanded(false), [shownItem]);

  if (state.status === "hidden") return null;
  const compact = compactSetting && !expanded;
  const coter = onPriceCheck && hotkeys.priceCheck && tradable(state) ? hotkeys.priceCheck : undefined;

  const footer = (
    <footer
      className={cx(
        "flex flex-wrap items-center justify-between gap-x-2 gap-y-1 border-t border-ink-700 pt-2 text-2xs text-text-subtle",
        compact ? "mt-2" : "mt-3",
      )}
    >
      <button type="button" onClick={onClose} className="flex items-center gap-1 hover:text-text-muted">
        <Kbd>{hotkeys.close}</Kbd> {t("fermer")}
      </button>
      {compactSetting && state.status === "ready" && !state.priceOnly && (
        <button
          type="button"
          onClick={() => setExpanded((v) => !v)}
          aria-expanded={expanded}
          className="hover:text-text-muted"
        >
          {expanded ? t("réduire") : t("détails")}
        </button>
      )}
      {coter && (
        <button
          type="button"
          onClick={onPriceCheck}
          className="ml-auto flex items-center gap-1 hover:text-text-muted"
          title={t("Cherche des objets comparables sur le site de trade depuis ton PC")}
        >
          <Kbd>{coter}</Kbd> {t("coter")}
        </button>
      )}
      {state.status === "ready" && !state.priceOnly && state.delta && state.delta.support !== "unsupported" && (
        <button
          type="button"
          onClick={onUpgradeSearch}
          className="flex items-center gap-1 hover:text-text-muted"
          title={t("Lance une recherche de trade pondérée depuis ton PC")}
        >
          <Icon name="search" size={11} /> <Kbd>{hotkeys.upgradeSearch}</Kbd> {compact ? t("chercher") : t("chercher mieux")}
        </button>
      )}
      {footerExtra}
    </footer>
  );
  const sh = (children: React.ReactNode) => (
    <Shell compact={compact} wide={!!details && !compact && state.status === "ready" && state.priceOnly === true} aside={aside} footer={footer} className={className}>
      {children}
      {details}
    </Shell>
  );
  const divider = <div className={cx("augur-divider", compact ? "my-2" : "my-3")} />;

  switch (state.status) {
    case "evaluating":
      return sh(
        <>
          <div aria-busy="true" aria-label={t("Analyse de l'objet")}>
            {state.item ? <ItemHeader item={state.item} /> : <Shimmer className="block h-6 w-48" />}
            {divider}
            <Shimmer className="block h-4 w-24" />
            <Shimmer className="mt-1.5 block h-8 w-40" />
            <Shimmer className="mt-3 block h-4 w-full" />
            <Shimmer className="mt-1.5 block h-4 w-full" />
          </div>
        </>,
      );

    case "noCharacter":
      return sh(
        <>
          <ItemHeader item={state.item} />
          {state.pricing && flags?.tradePriceCheck !== false && (
            <div className="mt-2">
              <PriceTag pricing={state.pricing} price={state.price} note={state.priceNote} priceCheckKey={coter} prominent now={now} />
            </div>
          )}
          {divider}
          <StatePanel icon="user" title={t("Aucun personnage importé")} variant="info">
            {t("Importe ton personnage depuis la fenêtre Augur (code Path of Building) pour voir le gain de DPS et d'EHP.")}
          </StatePanel>
        </>,
      );

    case "unrecognized":
      return sh(
        <>
          <StatePanel icon="alert" title={t("Objet non reconnu")} variant="warn">
            {t(state.error.message)}
            <p className="mt-1 text-2xs text-text-subtle">{t("Code : {code}", { code: state.error.code })}</p>
          </StatePanel>
        </>,
      );

    case "disabled":
      return sh(
        <>
          <StatePanel icon="pause" title={t("Copilot en pause")} variant="neutral">
            {t(state.reason)}
          </StatePanel>
        </>,
      );

    case "ready": {
      const { item, delta, price, pricing, rateLimit, character, priceOnly, priceNote } = state;
      if (priceOnly) {
        return sh(
          <>
            <ItemHeader item={item} />
            <div className="mt-2">
              <PriceTag
                pricing={pricing}
                price={price}
                rateLimit={rateLimit}
                note={priceNote}
                priceCheckKey={coter}
                prominent
                now={now}
              />
            </div>
          </>,
        );
      }
      return sh(
        <>
          <div className="flex items-start justify-between gap-2">
            <ItemHeader item={item} />
            {delta && <SupportBadge level={delta.support} />}
          </div>
          {character && !compact && (
            <p className="mt-0.5 text-2xs text-text-subtle">
              {t("comparé à")}{" "}
              <span className="text-text-muted">
                {character.name} ({character.class} {character.level})
              </span>
            </p>
          )}

          {/* Prix en haut, juste sous le nom de l'objet : c'est la première chose lue. */}
          {flags?.tradePriceCheck !== false && (
            <div className="mt-2">
              <PriceTag
                pricing={pricing}
                price={price}
                rateLimit={rateLimit}
                note={priceNote}
                priceCheckKey={coter}
                prominent
                now={now}
              />
            </div>
          )}

          {divider}
          {delta ? (
            <DeltaPanel delta={delta} price={price} exaltedPerDivine={exaltedPerDivine} compact={compact} />
          ) : (
            <StatePanel icon="pause" title={t("Comparaison en pause")} variant="neutral">
              {t("Le calcul du gain est coupé temporairement. Le prix reste disponible.")}
            </StatePanel>
          )}

          {item.mods.length > 0 && !compact && (
            <div className="mt-3">
              <button
                type="button"
                onClick={() => setShowMods((v) => !v)}
                aria-expanded={showMods}
                className="text-2xs text-text-subtle hover:text-text-muted"
              >
                {showMods ? t("Masquer les {n} mods", { n: item.mods.length }) : t("Afficher les {n} mods", { n: item.mods.length })}
              </button>
              {showMods && <ItemTooltip item={item} className="mt-2" />}
            </div>
          )}

        </>,
      );
    }
  }
}
