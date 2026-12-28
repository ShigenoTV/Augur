import { useContext } from "react";
import {
  commands,
  type BuildCraftPlan,
  type BuildCraftPlanPoe1,
  type CraftGeneration,
  type CraftGenerationPoe1,
  type ForgePlanRequest,
  type ForgePoe1Request,
} from "../bridge";
import { useCout } from "./devise";
import { AffichagePoe1Context, deviseSaisiePoe1, useCoutPoe1, versChaos } from "./devisePoe1";

export type JeuCraft = "poe1" | "poe2";
export type Generation = CraftGeneration | CraftGenerationPoe1;
export type PlanBuild = BuildCraftPlan | BuildCraftPlanPoe1;

/** Ce qui change d'un jeu à l'autre pour le craft généré et le plan du build. */
export type OutilsCraft = {
  /** Montant formaté dans la monnaie d'affichage du jeu. */
  format: (v: number | null | undefined) => string;
  /** Unité de saisie du budget (« exalts », « c », « div »). */
  unite: string;
  /** Budget saisi → montant envoyé au calcul (Exalted en PoE 2, Chaos en PoE 1). */
  versCalcul: (v: number) => number;
  budgetParDefaut: string;
  generer: (slot: string, budget: number, options: { ilvl: number | null; baseId: string | null; fromCopied: boolean }) => Promise<Generation>;
  planifier: (budget: number) => Promise<PlanBuild>;
  suivre: (demande: ForgePlanRequest | ForgePoe1Request) => Promise<unknown>;
  acheterBase: (baseId: string, ilvl: number) => Promise<string>;
  bases: () => Promise<{ id: string; nom: string; classe: string }[]>;
};

export function useOutilsCraft(jeu: JeuCraft): OutilsCraft {
  const formatEx = useCout();
  const formatC = useCoutPoe1();
  const { affichage } = useContext(AffichagePoe1Context);
  if (jeu === "poe1") {
    return {
      format: formatC,
      unite: deviseSaisiePoe1(affichage),
      versCalcul: (v) => versChaos(v, affichage),
      budgetParDefaut: "100",
      generer: (slot, budget, o) => commands.generateCraftPoe1(slot, budget, o),
      planifier: (budget) => commands.planBuildCraftPoe1(budget),
      suivre: (d) => commands.followProposedCraftPoe1(d as ForgePoe1Request),
      acheterBase: (id, ilvl) => commands.openBaseTradePoe1(id, ilvl),
      bases: () => commands.getForgePoe1Bases(),
    };
  }
  return {
    format: formatEx,
    unite: "exalts",
    versCalcul: (v) => v,
    budgetParDefaut: "50",
    generer: (slot, budget, o) => commands.generateCraft(slot, budget, o),
    planifier: (budget) => commands.planBuildCraft(budget),
    suivre: (d) => commands.planForgeCraft(d as ForgePlanRequest),
    acheterBase: (id, ilvl) => commands.openBaseTrade(id, ilvl),
    bases: () => commands.getForgeBases(),
  };
}
