import { nt, t } from "./i18n";
import type { Element, PriceSource } from "../types";

/** Libellés français des emplacements (identifiants du contrat). */
const slots: Record<string, string> = {
  weapon1: nt("Arme"),
  weapon2: nt("Arme secondaire"),
  offhand1: nt("Main gauche"),
  offhand2: nt("Main gauche (set II)"),
  helmet: nt("Casque"),
  bodyArmour: nt("Armure"),
  gloves: nt("Gants"),
  boots: nt("Bottes"),
  belt: nt("Ceinture"),
  amulet: nt("Amulette"),
  ring1: nt("Anneau gauche"),
  ring2: nt("Anneau droit"),
  flask: nt("Flacon"),
  charm: nt("Charme"),
};

export function slotLabel(slot: string): string {
  const label = slots[slot];
  return label ? t(label) : slot;
}

const elements: Record<Element, string> = {
  fire: nt("Résistance au feu"),
  cold: nt("Résistance au froid"),
  lightning: nt("Résistance à la foudre"),
  chaos: nt("Résistance au chaos"),
};

export function elementLabel(element: Element): string {
  return t(elements[element]);
}

/** Fiches mécaniques connues ; sinon l'identifiant est rendu lisible. */
const mechanics: Record<string, string> = {
  "electrocute-buildup": nt("Electrocute : seuil de buildup"),
  "shock-buildup": nt("Shock : buildup"),
  "ignite-buildup": nt("Ignite : buildup"),
  "freeze-buildup": nt("Freeze : buildup"),
  "heavy-stun": nt("Heavy Stun"),
  "weapon-set-passives": nt("Set d'armes : bonus passifs du set"),
  "spirit-reservation": nt("Réservation de Spirit"),
  "damage-order": nt("Ordre des opérations des dégâts"),
  "formules-supposees": nt("Formules de dégâts encore à mesurer en jeu"),
  "mods-objet-non-traduits": nt("Certains mods de cet objet ne sont pas comptés"),
  "mods-equipement-non-traduits": nt("Certains mods de ton équipement ne sont pas comptés"),
  "passifs-non-traduits": nt("Certains passifs ne sont pas comptés"),
  "supports-non-modelises": nt("Certains supports ne sont pas comptés"),
  "formule-generique": nt("Sort pas encore vérifié en jeu (calcul générique)"),
  "cadence-declenchement": nt("Sort déclenché : cadence supposée"),
  "minion-relatif": nt("Minions : DPS relatif (le % reste juste)"),
  "degats-dans-le-temps": nt("Dégâts dans le temps : un seul effet actif supposé"),
  "double-arme": nt("Deux armes : attaques en alternance supposées"),
  ailments: nt("Ailments (ignite, poison, saignement) : calcul moyen supposé"),
  "arbre-autre-version": nt("Build fait sur une autre version de l'arbre"),
  defense: nt("EHP et résistances : vie, bouclier, armure (détail)"),
};

export function mechanicLabel(id: string): string {
  const known = mechanics[id];
  if (known) return t(known).replace(" : ", " : ");
  const words = id.replace(/[-_]/g, " ");
  return words.charAt(0).toUpperCase() + words.slice(1);
}

const currencies: Record<string, string> = {
  exalted: "ex",
  divine: "div",
  chaos: "chaos",
};

export function currencyShort(currency: string): string {
  return currencies[currency] ?? currency;
}

const sources: Record<PriceSource, string> = {
  trade: nt("trade"),
  currencyExchange: nt("cote du marché"),
  model: nt("estimation"),
};

export function priceSourceLabel(source: PriceSource): string {
  return t(sources[source]);
}
