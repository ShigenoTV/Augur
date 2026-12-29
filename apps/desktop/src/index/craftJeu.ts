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
import { AffichageContext, AFFICHAGE_EX, formatCout, useCout } from "./devise";
import { coursPoe1, coursPoe2 } from "./deviseBudget";
import { AFFICHAGE_CHAOS, AffichagePoe1Context, formatPoe1, useCoutPoe1 } from "./devisePoe1";
import { useBudgetSaisi, type BudgetSaisi } from "./DeviseBudgetSelect";

export type JeuCraft = "poe1" | "poe2";
export type Generation = CraftGeneration | CraftGenerationPoe1;
export type PlanBuild = BuildCraftPlan | BuildCraftPlanPoe1;

/** Ce qui change d'un jeu à l'autre pour le craft généré et le plan du build. */
export type OutilsCraft = {
  /** Montant formaté dans la monnaie d'affichage du jeu. */
  format: (v: number | null | undefined) => string;
  /** Monnaie de saisie du budget (choix du joueur, gardé) et conversion vers le calcul. */
  monnaie: BudgetSaisi;
  /** Montant dans la monnaie des calculs (Exalted en PoE 2, Chaos en PoE 1), sans conversion. */
  formatBase: (v: number) => string;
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
  const { affichage: affichagePoe2 } = useContext(AffichageContext);
  const monnaie = useBudgetSaisi(
    jeu,
    jeu === "poe1" ? coursPoe1(affichage) : coursPoe2(affichagePoe2),
    jeu === "poe1" ? affichage.devise : undefined,
  );
  if (jeu === "poe1") {
    return {
      format: formatC,
      monnaie,
      formatBase: (v) => formatPoe1(v, AFFICHAGE_CHAOS),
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
    monnaie,
    formatBase: (v) => formatCout(v, AFFICHAGE_EX),
    budgetParDefaut: "50",
    generer: (slot, budget, o) => commands.generateCraft(slot, budget, o),
    planifier: (budget) => commands.planBuildCraft(budget),
    suivre: (d) => commands.planForgeCraft(d as ForgePlanRequest),
    acheterBase: (id, ilvl) => commands.openBaseTrade(id, ilvl),
    bases: () => commands.getForgeBases(),
  };
}
