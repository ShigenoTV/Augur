import type { CopilotView, ItemDelta, OverlayState, ParsedItem, PriceEstimate, PricingState } from "@augur/ui";
import { isAppError } from "../bridge";

/** Délai avant d'afficher l'état « analyse » : en dessous, pas de clignotement. */
export const EVALUATING_DELAY_MS = 150;

export interface CopilotDeps {
  overlayState: () => Promise<OverlayState>;
  evaluate: (item: ParsedItem) => Promise<ItemDelta>;
  price: (item: ParsedItem) => Promise<PriceEstimate>;
}

/** Objets sans comparaison au build (monnaies, essences, gemmes, Waystones…) : seul le prix compte. */
export function priceOnly(item: ParsedItem): boolean {
  return item.rarity === "currency" || item.rarity === "gem" || item.rarity === "other" || item.itemClass === "Waystones";
}

/** Wombgift (Breach) : ni empilable ni coté par le marché, il se cote sur le trade par son niveau d'objet. */
export function wombgift(item: ParsedItem): boolean {
  return item.itemClass === "Wombgifts" || item.baseType.endsWith(" Wombgift");
}

/**
 * Monnaie que ni l'échange de devises ni poe.ninja ne cotent (peu échangée, nouvelle…) : cote
 * trade par son nom, en secours, sur le raccourci de cote.
 */
export function tradeFallback(item: ParsedItem): boolean {
  return item.rarity === "currency";
}

/** Équipement de toute rareté (normal, magique, rare, unique) et Wombgifts : cote trade à la demande (raccourci du joueur). */
export function tradable(item: ParsedItem): boolean {
  return item.rarity === "unique" || item.rarity === "rare" || item.rarity === "magic" || item.rarity === "normal" || wombgift(item);
}

/**
 * Vue de départ de la cote seule (raccourci de cote sans Ctrl+C préalable) : l'objet et son
 * prix, sans comparaison au personnage. L'équipement attend la cote trade, le reste la cote
 * du marché.
 */
export function quickPriceView(item: ParsedItem): CopilotView {
  return { status: "ready", item, priceOnly: true, pricing: "pending" };
}

/** Objet normal : seule la base est cotée, beaucoup d'annonces au prix plancher. */
export const NOTE_BASE_NORMALE = "Objet normal : cote de la base seule, à prendre comme un ordre d'idée.";

type Pricing = { price?: PriceEstimate; pricing: PricingState; priceNote?: string };

/** Prix estimé (cote du marché), ou pourquoi il n'y en a pas. */
async function estimate(item: ParsedItem, deps: CopilotDeps): Promise<Pricing> {
  try {
    return { price: await deps.price(item), pricing: "done" };
  } catch (err) {
    if (!isAppError(err)) return { pricing: "unavailable" };
    if (err.code === "featureDisabled") return { pricing: "disabled" };
    // Pas de cote automatique : l'équipement se cote sur le trade (message du raccourci).
    if (err.code === "unsupported")
      return { pricing: "unpriced", priceNote: tradable(item) || tradeFallback(item) ? undefined : err.message };
    return { pricing: "unavailable", priceNote: err.message };
  }
}

/**
 * Enchaînement d'un Ctrl+C sur un objet déjà parsé par le cœur Rust :
 * personnage, évaluation, prix. `emit` est appelé à chaque étape visible ;
 * le résultat final est renvoyé. Le prix ne dépend pas du personnage.
 */
export async function runCopilot(
  item: ParsedItem,
  deps: CopilotDeps,
  emit: (v: CopilotView) => void,
): Promise<CopilotView> {
  if (priceOnly(item)) {
    emit({ status: "ready", item, pricing: "pending", priceOnly: true });
    const view: CopilotView = { status: "ready", item, priceOnly: true, ...(await estimate(item, deps)) };
    emit(view);
    return view;
  }

  const state = await deps.overlayState().catch(() => null);
  const noCharacter = async (): Promise<CopilotView> => {
    emit({ status: "noCharacter", item, pricing: "pending" });
    const view: CopilotView = { status: "noCharacter", item, ...(await estimate(item, deps)) };
    emit(view);
    return view;
  };
  if (!state?.character) return noCharacter();

  let delta: ItemDelta | undefined;
  try {
    delta = await deps.evaluate(item);
  } catch (err) {
    if (isAppError(err) && err.code === "noCharacter") return noCharacter();
    // featureDisabled ou commande absente : on garde l'objet et le prix.
  }

  const ready: CopilotView = { status: "ready", item, delta, pricing: "pending", character: state.character };
  emit(ready);
  const done: CopilotView = { ...ready, ...(await estimate(item, deps)) };
  emit(done);
  return done;
}
