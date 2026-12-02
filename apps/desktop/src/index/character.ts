import { t } from "@augur/ui";
import type { CharacterInfo } from "../bridge";

/** « Arc niveau 21, qualité 20 % » : la compétence comparée par l'overlay. */
export function describeSkill(info: CharacterInfo): string {
  const s = info.skill;
  if (!s) return t("Aucune compétence active dans le build");
  const quality = s.quality > 0 ? t(", qualité {q} %", { q: s.quality }) : "";
  return t("Compétence comparée : {nom} niveau {niveau}", { nom: s.name, niveau: s.level }) + quality;
}

/** « Compétence principale : Arc niveau 21 » : pour le personnage cible. */
export function describeTargetSkill(info: CharacterInfo): string {
  const s = info.skill;
  if (!s) return t("Aucune compétence active dans le build");
  return t("Compétence principale : {nom} niveau {niveau}", { nom: s.name, niveau: s.level });
}
