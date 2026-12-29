import "@augur/ui/styles.css";
import { CopilotOverlay, cx, fixtures, Icon, t, tn, useLangue, type CopilotView, type ParsedItem } from "@augur/ui";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { StrictMode, useEffect, useLayoutEffect, useRef, useState } from "react";
import { createRoot } from "react-dom/client";
import { commands, isAppError, isTauri, on, suivreLangue, OVERLAY_PAR_DEFAUT, OVERLAY_SCALE_MAX, OVERLAY_SCALE_MIN, type OverlaySettings } from "../bridge";
import { afficherRaccourci, SHORTCUTS_PAR_DEFAUT } from "../index/shortcuts";
import { ForgePoe1TipPanel, type ForgePoe1View } from "./ForgePoe1TipPanel";
import { ForgeTipPanel, type ForgeView } from "./ForgeTipPanel";
import { Poe1Panel, type Poe1EvalView, type Poe1View } from "./Poe1Panel";
import { TargetLine } from "./TargetLine";
import { CraftProposalPanel } from "./CraftProposalPanel";
import { ComparePanel } from "./ComparePanel";
import { nextComparison, type CompareEntry } from "./compare";
import { WaystonePanel } from "./WaystonePanel";
import { isAreaItem, normaliser, toggle as toggleWaystone } from "./waystone";
import { COTE_PAR_DEFAUT, EDITION_VIDE, type Edition, type Editable, type Game, type PriceSellers, type WaystoneSettings, type TargetProgress, type TradeListing, type TradeMod, type TradePriceCheck } from "../bridge";
import { QuickPriceDetails } from "./QuickPriceDetails";
import { TradeModsPanel } from "./TradeModsPanel";
import { ItemEditor } from "./ItemEditor";
import { UniquesPossibles } from "./UniquesPossibles";
import { choices } from "./tradeMods";
import { EVALUATING_DELAY_MS, NOTE_BASE_NORMALE, quickPriceView, runCopilot, tradable, tradeFallback } from "./copilot";

/** Taille de base de l'overlay, multipliée par le réglage « taille » (demande de Max du 13/12/2026). */
const OVERLAY_BASE_SCALE = 1.1;

/** Épingle l'overlay : il reste ouvert et à sa place jusqu'à Échap. */
function PinButton({ pinned, compact, onToggle }: { pinned: boolean; compact: boolean; onToggle: () => void }) {
  return (
    <button
      type="button"
      onClick={onToggle}
      aria-pressed={pinned}
      className={cx("flex items-center gap-1 hover:text-text-muted", pinned && "text-accent")}
      title={
        pinned
          ? t("Épinglé : l'overlay reste ouvert et à sa place. Glisse le bord du haut pour le déplacer.")
          : t("Épingler : l'overlay reste ouvert quand le curseur s'éloigne")
      }
    >
      <Icon name="pin" size={11} />
      {/* En compact, l'icône seule : le pied tient sur une ligne. */}
      {compact ? <span className="sr-only">{pinned ? t("épinglé") : t("épingler")}</span> : pinned ? t("épinglé") : t("épingler")}
    </button>
  );
}

/** Ouvre ou ferme la calculatrice (sa propre fenêtre d'overlay, qui reste ouverte). */
function CalcButton({ hotkey }: { hotkey: string }) {
  return (
    <button
      type="button"
      onClick={() => (isTauri() ? void commands.toggleCalculator().catch(() => undefined) : undefined)}
      className="flex items-center gap-1 hover:text-text-muted"
      title={hotkey ? t("Calculatrice ({touche})", { touche: hotkey }) : t("Calculatrice")}
    >
      {/* L'icône seule : le pied tient sur une ligne. */}
      <Icon name="calc" size={12} />
      <span className="sr-only">{t("calculatrice")}</span>
    </button>
  );
}

function Overlay() {
  // Tout l'overlay se redessine quand la langue change.
  useLangue();
  const [view, setView] = useState<CopilotView>(
    isTauri() ? { status: "hidden" } : fixtures.overlayStates[0]!.state,
  );
  const panel = useRef<HTMLDivElement>(null);
  const run = useRef(0);
  // Run dont l'affichage a déjà été signalé (chrono « Ctrl+C → overlay »).
  const signale = useRef(0);
  const [measuring, setMeasuring] = useState(false);
  // Plan Forge suivi : l'objet copié est celui du craft en cours.
  const [forge, setForge] = useState<ForgeView | null>(null);
  // Raccourcis choisis dans Réglages, relus à chaque objet copié.
  const [raccourcis, setRaccourcis] = useState(SHORTCUTS_PAR_DEFAUT);
  // Affichage choisi dans Réglages : compact, taille, épinglage.
  const [affichage, setAffichage] = useState<OverlaySettings>(OVERLAY_PAR_DEFAUT);
  // Recherche d'upgrades (Alt+U) : objet affiché et résultat de la dernière demande.
  const shown = useRef<CopilotView>(view);
  shown.current = view;
  const [search, setSearch] = useState<{ ok: boolean; text: string } | null>(null);
  // Unique non identifié : uniques possibles pour sa base, et celui choisi pour la cote.
  const [uniques, setUniques] = useState<{ item: ParsedItem; names: string[]; chosen: string | null } | null>(null);
  // Contrôle des Waystones (PoE 2) et des cartes (PoE 1) : l'objet copié et les marques du joueur,
  // gardées à part pour chaque jeu.
  const [waystone, setWaystone] = useState<{ item: ParsedItem; settings: WaystoneSettings; game: Game } | null>(null);
  const changeWaystone = (change: (s: WaystoneSettings) => WaystoneSettings) => {
    if (!waystone) return;
    const settings = change(waystone.settings);
    setWaystone({ ...waystone, settings });
    if (isTauri()) void commands.setWaystoneCheck(settings, waystone.game).catch(() => undefined);
  };
  // PoE 1 : objet copié, cote poe.ninja et recherche de trade.
  const [poe1, setPoe1] = useState<Poe1View | null>(null);
  const [poe1Eval, setPoe1Eval] = useState<Poe1EvalView>({ status: "none" });
  // Plan Forge PoE 1 suivi : l'objet copié est celui du craft en cours.
  const [forgePoe1, setForgePoe1] = useState<ForgePoe1View | null>(null);
  const poe1Shown = useRef<Poe1View | null>(null);
  poe1Shown.current = poe1;
  // Objet copié face à l'objet de la cible (personnage cible de Copilot).
  const [target, setTarget] = useState<TargetProgress | null>(null);
  const targetShown = useRef<TargetProgress | null>(null);
  targetShown.current = target;
  // Deux objets côte à côte : l'objet copié face au précédent du même emplacement,
  // ou face à la référence fixée par le joueur.
  const [compare, setCompare] = useState<{ reference: CompareEntry | null; current: CompareEntry } | null>(null);
  const previousEntry = useRef<CompareEntry | null>(null);
  const [locked, setLocked] = useState<CompareEntry | null>(null);
  const lockedShown = useRef<CompareEntry | null>(null);
  lockedShown.current = locked;
  const recordEntry = (entry: CompareEntry, id: number) => {
    if (run.current !== id) return;
    const r = nextComparison(entry, previousEntry.current, lockedShown.current);
    previousEntry.current = r.previous;
    setCompare({ reference: r.reference, current: entry });
  };
  // Alt+U vise l'objet de la cible (Réglages).
  const searchTarget = useRef(false);
  const openTargetSearch = (slot: string) => {
    setSearch({ ok: true, text: t("Préparation de la recherche de l'objet cible…") });
    void commands
      .openTargetSearch(slot)
      .then((r) =>
        setSearch({
          ok: true,
          text: r.unique
            ? t("Recherche de {nom} ouverte dans ton navigateur.", { nom: r.unique })
            : t("Recherche de l'objet cible ouverte dans ton navigateur : {mods}{ignores}.", {
                mods: tn(r.filters.length, "{n} mod", "{n} mods"),
                ignores: r.ignored.length > 0 ? ` (${tn(r.ignored.length, "{n} non cherché", "{n} non cherchés")})` : "",
              }),
        }),
      )
      .catch((error: unknown) => setSearch({ ok: false, text: isAppError(error) ? error.message : String(error) }));
  };
  const openPoe1Trade = () => {
    if (poe1Shown.current?.status !== "ready") return;
    setSearch({ ok: true, text: t("Path of Building pèse les stats de cet emplacement…") });
    void commands
      .openPoe1UpgradeSearch()
      .then((r) =>
        setSearch({
          ok: true,
          text:
            r.stats.length > 0
              ? t("Recherche d'upgrades ouverte dans ton navigateur : {stats}", {
                  stats: `${r.stats.slice(0, 3).join(", ")}${r.stats.length > 3 ? "…" : ""}`,
                })
              : t("Recherche de l'objet ouverte dans ton navigateur."),
        }),
      )
      .catch((error: unknown) => setSearch({ ok: false, text: isAppError(error) ? error.message : String(error) }));
  };
  const openSearch = () => {
    const cible = targetShown.current;
    if (searchTarget.current && cible && cible.status !== "reached") return openTargetSearch(cible.slot);
    if (poe1Shown.current) return openPoe1Trade();
    const v = shown.current;
    if (v.status !== "ready" || !v.delta || v.delta.support === "unsupported") return;
    setSearch({ ok: true, text: t("Préparation de la recherche…") });
    void commands
      .openUpgradeSearch(v.item)
      .then((r) =>
        setSearch({
          ok: true,
          text: (r.withDps
            ? t("Recherche ouverte dans ton navigateur : {stats}", { stats: r.stats.slice(0, 3).join(", ") })
            : t("Recherche ouverte dans ton navigateur (défense seule) : {stats}", { stats: r.stats.slice(0, 3).join(", ") })) +
            (r.stats.length > 3 ? "…" : ""),
        }),
      )
      .catch((error: unknown) => setSearch({ ok: false, text: isAppError(error) ? error.message : String(error) }));
  };
  // Cote trade (Alt+D) : une recherche à la fois, résultats ouvrables dans le navigateur.
  const [trade, setTrade] = useState<TradeInfo | null>(null);
  const tradeBusy = useRef(false);
  const [tradeRunning, setTradeRunning] = useState(false);
  // Mods de l'objet à cocher pour la cote (comme Exiled Exchange 2) : la liste
  // arrive avec la première cote ; une fois modifiée, Alt+D cote avec elle.
  const [tradeMods, setTradeMods] = useState<TradeMod[] | null>(null);
  const tradeModsShown = useRef<TradeMod[] | null>(null);
  tradeModsShown.current = tradeMods;
  const tradeModsTouched = useRef(false);
  // Toutes les bases de la catégorie au lieu de celle de l'objet, et base de l'objet.
  const [tradeBase, setTradeBase] = useState<{ base: string; anyBase: boolean } | null>(null);
  const tradeBaseShown = useRef(tradeBase);
  tradeBaseShown.current = tradeBase;
  // Vendeurs cherchés (Réglages) : changeables dans l'overlay, la cote est relancée une fois.
  const [vendeurs, setVendeurs] = useState<PriceSellers>("both");
  const changeVendeurs = (v: PriceSellers) => {
    setVendeurs(v);
    void commands
      .getSettings()
      .then((s) => commands.setPriceCheck({ ...COTE_PAR_DEFAUT, ...s.priceCheck, sellers: v }))
      .then(() => priceCheck(true))
      .catch(() => undefined);
  };
  // Éditeur de la cote : runes et qualité ajoutées à l'objet avant de le coter.
  const [editable, setEditable] = useState<Editable | null>(null);
  const [edition, setEdition] = useState<Edition>(EDITION_VIDE);
  const editionShown = useRef(edition);
  editionShown.current = edition;
  const changeEdition = (e: Edition) => {
    setEdition(e);
    editionShown.current = e;
    // Objet modifié : ses mods changent, la cote repart de la sélection automatique.
    tradeModsTouched.current = false;
    setTradeMods(null);
    tradeModsShown.current = null;
    priceCheck();
  };
  const changeTradeMods = (mods: TradeMod[]) => {
    tradeModsTouched.current = true;
    setTradeMods(mods);
  };
  const changeTradeAnyBase = (anyBase: boolean) => {
    tradeModsTouched.current = true;
    setTradeBase((b) => (b ? { ...b, anyBase } : b));
  };
  const editableFor = useRef<string | null>(null);
  const chercherUniques = (item: ParsedItem, id: number) => {
    setUniques(null);
    if (item.rarity !== "unique" || !item.unidentified) return;
    void commands
      .getSettings()
      .then((s) => (s.game === "poe1" ? [] : commands.getPossibleUniques(item)))
      .then((names) => run.current === id && names.length > 0 && setUniques({ item, names, chosen: null }))
      .catch(() => undefined);
  };
  const choisirUnique = (name: string) => {
    const u = uniques;
    if (!u || tradeBusy.current) return;
    void commands
      .identifyUnique(u.item, name)
      .then((identifie) => {
        setUniques({ ...u, chosen: name });
        setTradeMods(null);
        tradeModsShown.current = null;
        tradeModsTouched.current = false;
        const vue = quickPriceView(identifie);
        setView(vue);
        priceCheck(false, vue);
      })
      .catch((error: unknown) => setSearch({ ok: false, text: isAppError(error) ? error.message : String(error) }));
  };
  const priceCheck = (avecChoix = false, vue?: CopilotView) => {
    const v = vue ?? shown.current;
    if (v.status !== "ready" && v.status !== "noCharacter") return;
    // Monnaie : le trade seulement quand le marché ne l'a pas cotée.
    const secours = tradeFallback(v.item) && (v.pricing === "unpriced" || v.pricing === "unavailable" || v.price?.source === "trade");
    if (!tradable(v.item) && !secours) return;
    if (tradeBusy.current) {
      // Cote seule pendant une autre cote : une recherche à la fois (limites GGG).
      if (vue) setView({ ...v, pricing: "unavailable", priceNote: t("Une cote est déjà en cours : rappuie dans un instant.") });
      return;
    }
    if (poe1Shown.current) return;
    const id = run.current;
    const selection = tradeModsShown.current;
    const mods = selection && (avecChoix || tradeModsTouched.current) ? choices(selection) : undefined;
    const anyBase = mods ? (tradeBaseShown.current?.anyBase ?? false) : false;
    tradeBusy.current = true;
    setTradeRunning(true);
    if (!mods) setTrade(null);
    setView({ ...v, price: undefined, pricing: "pending", priceNote: undefined });
    const edition = editionShown.current;
    if (!editableFor.current || editableFor.current !== v.item.rawText) {
      editableFor.current = v.item.rawText;
      void commands
        .getItemEditable(v.item)
        .then((e) => run.current === id && setEditable(e))
        .catch(() => undefined);
    }
    void commands
      .tradePriceCheck(v.item, mods, anyBase, edition.augments.length > 0 || edition.qualite !== null ? edition : null)
      .then((r) => {
        if (run.current !== id) return;
        setTrade({
          url: r.url,
          total: r.total,
          ignored: r.ignored.length,
          widened: r.widened ?? null,
          minMods: r.minMods ?? 0,
          totalMods: r.totalMods ?? 0,
          listings: r.listings ?? [],
          sellFast: r.sellFast ?? null,
          staleExcluded: r.staleExcluded ?? 0,
          searchesLeft: r.searchesLeft ?? null,
          searchesWindowS: r.searchesWindowS ?? null,
        });
        setTradeMods(r.mods ?? []);
        setTradeBase(r.base ? { base: r.base, anyBase: r.anyBase ?? false } : null);
        tradeModsTouched.current = r.custom ?? false;
        setView({
          ...v,
          price: r.price ?? undefined,
          pricing: r.price ? "done" : "unpriced",
          priceNote: r.price
            ? v.item.rarity === "normal"
              ? t(NOTE_BASE_NORMALE)
              : undefined
            : r.custom
              ? t("Aucune annonce comparable en ligne : décoche des mods, baisse leur valeur ou cherche toutes les bases.")
              : t("Aucune annonce comparable en ligne."),
        });
      })
      .catch((error: unknown) => {
        if (run.current !== id) return;
        setView({ ...v, price: undefined, pricing: "unavailable", priceNote: isAppError(error) ? error.message : String(error) });
      })
      .finally(() => {
        tradeBusy.current = false;
        setTradeRunning(false);
      });
  };
  const hotkeys = {
    close: afficherRaccourci(raccourcis.closeOverlay),
    upgradeSearch: afficherRaccourci(raccourcis.upgradeSearch),
    priceCheck: afficherRaccourci(raccourcis.priceCheck ?? SHORTCUTS_PAR_DEFAUT.priceCheck),
  };

  // Taille de l'overlay : variable CSS lue par chaque panneau (zoom).
  useEffect(() => {
    const pct = Math.min(OVERLAY_SCALE_MAX, Math.max(OVERLAY_SCALE_MIN, affichage.scale || 100));
    // Base agrandie de 10 % (demande de Max du 13/12/2026) : 100 % dans Réglages = ×1,1.
    document.documentElement.style.setProperty("--augur-scale", String((pct / 100) * OVERLAY_BASE_SCALE));
  }, [affichage.scale]);

  useEffect(() => {
    if (!isTauri()) return;
    void commands
      .getSettings()
      .then((s) => s.overlay && setAffichage(s.overlay))
      .catch(() => undefined);
    const unlisten = on.overlaySettings(setAffichage);
    return () => void unlisten.then((f) => f());
  }, []);

  const togglePin = () => {
    if (!isTauri()) return setAffichage((a) => ({ ...a, pinned: !a.pinned }));
    void commands
      .setOverlayPinned(!affichage.pinned)
      .then((s) => s.overlay && setAffichage(s.overlay))
      .catch(() => undefined);
  };
  const pin = (
    // Calculatrice et épinglage ensemble : si le pied déborde, ils passent à la ligne d'un bloc.
    <span className="ml-auto flex items-center gap-2">
      <CalcButton hotkey={raccourcis.calculator ? afficherRaccourci(raccourcis.calculator) : ""} />
      <PinButton pinned={affichage.pinned} compact={affichage.compact} onToggle={togglePin} />
    </span>
  );

  useEffect(() => {
    if (!isTauri()) return;
    void commands
      .getMeasureStatus()
      .then((s) => setMeasuring(s.active))
      .catch(() => undefined);
    const unlisten = on.measureSession((s) => setMeasuring(s.active));
    return () => void unlisten.then((f) => f());
  }, []);

  useEffect(() => {
    if (!isTauri()) return;
    const unlisten = [
      on.itemCopied((item) => {
        const id = ++run.current;
        setSearch(null);
        setTrade(null);
        setTradeMods(null);
        setTradeBase(null);
        tradeModsTouched.current = false;
        setEditable(null);
        setEdition(EDITION_VIDE);
        editionShown.current = EDITION_VIDE;
        editableFor.current = null;
        setPoe1(null);
        setCompare(null);
        // Les panneaux Forge restent affichés pendant le calcul : un nouvel essai met à jour le
        // même panneau au lieu d'en rouvrir un.
        setTarget(null);
        setWaystone(null);
        chercherUniques(item, id);
        // Premier résultat affiché pour cet objet : fin du chrono « Ctrl+C → overlay ».
        const signaler = () => {
          if (run.current !== id || signale.current === id) return;
          signale.current = id;
          void commands.overlayReady().catch(() => undefined);
        };
        const settings = commands.getSettings().catch(() => null);
        void settings.then((s) => {
          const game: Game = s?.game === "poe1" ? "poe1" : "poe2";
          if (run.current === id && isAreaItem(item, game)) {
            setWaystone({ item, game, settings: normaliser(game === "poe1" ? s?.maps : s?.waystones) });
          }
          if (!s) return;
          setRaccourcis({ ...SHORTCUTS_PAR_DEFAUT, ...s.shortcuts });
          if (s.overlay) setAffichage(s.overlay);
          setVendeurs(s.priceCheck?.sellers ?? "both");
          searchTarget.current = s.upgradeSearchTarget ?? false;
        });
        // Où en est cet objet par rapport à celui de la cible (rien sans cible).
        void commands
          .getTargetProgress()
          .then((cible) => run.current === id && setTarget(cible))
          .catch(() => undefined);
        const emit = (v: CopilotView) => {
          if (run.current !== id) return;
          setView(v);
          if (v.status !== "evaluating") signaler();
        };
        const startCopilot = () => {
          // L'état « analyse » n'apparaît que si le calcul dépasse 150 ms.
          const slow = setTimeout(() => emit({ status: "evaluating" }), EVALUATING_DELAY_MS);
          let compared = false;
          void runCopilot(
            item,
            {
              overlayState: commands.getOverlayState,
              evaluate: commands.evaluateItem,
              price: commands.estimatePrice,
            },
            (v) => {
              clearTimeout(slow);
              emit(v);
              // Le delta arrive une fois ; le prix peut suivre dans d'autres vues.
              if (!compared && v.status === "ready" && v.delta && !v.priceOnly) {
                compared = true;
                recordEntry({ key: item.rawText, name: item.name ?? item.baseType, game: "poe2", delta: v.delta }, id);
              }
            },
          );
        };
        // Un plan Forge suivi passe d'abord : l'objet copié peut être le craft en cours.
        const startPoe1Copilot = () => {
          setForgePoe1(null);
          setView({ status: "hidden" });
          setPoe1({ status: "loading" });
          setPoe1Eval({ status: "loading" });
          // Comparaison avec le build (Path of Building) en parallèle de la cote.
          void commands
            .evaluatePoe1Item()
            .then((evaluation) => {
              if (run.current !== id) return;
              setPoe1Eval({ status: "ready", evaluation });
              signaler();
              recordEntry({ key: item.rawText, name: item.name ?? item.baseType, game: "poe1", delta: evaluation.delta }, id);
            })
            .catch((error: unknown) => {
              if (run.current !== id) return;
              signaler();
              if (!isAppError(error)) return setPoe1Eval({ status: "error", message: String(error) });
              if (error.code === "noCharacter") return setPoe1Eval({ status: "noCharacter" });
              if (error.code === "unsupported") return setPoe1Eval({ status: "none" });
              setPoe1Eval({ status: "error", message: error.message });
            });
          void commands
            .getPoe1ItemInfo()
            .then((info) => run.current === id && setPoe1({ status: "ready", info }))
            .catch(
              (error: unknown) =>
                run.current === id && setPoe1({ status: "error", message: isAppError(error) ? error.message : String(error) }),
            );
        };
        // Un plan Forge PoE 1 suivi passe d'abord, comme en PoE 2.
        const startPoe1 = () => {
          setForge(null);
          void commands
            .getForgePoe1Advice()
            .then((tip) => {
              if (run.current !== id) return;
              if (!tip) return startPoe1Copilot();
              setView({ status: "hidden" });
              setPoe1(null);
              setForgePoe1({ status: "tip", tip });
              signaler();
            })
            .catch((error: unknown) => {
              if (run.current !== id) return;
              if (!isAppError(error)) return startPoe1Copilot();
              setView({ status: "hidden" });
              setPoe1(null);
              setForgePoe1({ status: "error", message: error.message });
            });
        };
        const startCopilotSansForge = () => {
          setForge(null);
          startCopilot();
        };
        const startPoe2 = () => {
          setForgePoe1(null);
          void commands
            .getForgeAdvice()
            .then((tip) => {
              if (run.current !== id) return;
              if (!tip) return startCopilotSansForge();
              setView({ status: "hidden" });
              setForge({ status: "tip", tip });
              signaler();
            })
            .catch((error: unknown) => {
              if (run.current !== id) return;
              if (!isAppError(error)) return startCopilotSansForge();
              setView({ status: "hidden" });
              setForge({ status: "error", error });
            });
        };
        void settings.then((s) => {
          if (run.current !== id) return;
          if (s?.game === "poe1") return startPoe1();
          startPoe2();
        });
      }),
      // Raccourci de cote sans Ctrl+C préalable : l'objet survolé, coté seul (sans Copilot ni Forge).
      on.itemPriceCheck((item) => {
        const id = ++run.current;
        setSearch(null);
        setTrade(null);
        setTradeMods(null);
        setTradeBase(null);
        tradeModsTouched.current = false;
        setEditable(null);
        setEdition(EDITION_VIDE);
        editionShown.current = EDITION_VIDE;
        editableFor.current = null;
        setPoe1(null);
        setForge(null);
        setForgePoe1(null);
        setTarget(null);
        setCompare(null);
        setWaystone(null);
        chercherUniques(item, id);
        const reglages = commands.getSettings().catch(() => null);
        void reglages.then((s) => {
          if (!s) return;
          setRaccourcis({ ...SHORTCUTS_PAR_DEFAUT, ...s.shortcuts });
          if (s.overlay) setAffichage(s.overlay);
          setVendeurs(s.priceCheck?.sellers ?? "both");
        });
        void reglages.then((s) => {
          if (run.current !== id) return;
          if (s?.game === "poe1") return startQuickPoe1();
          startQuickPoe2();
        });
        // PoE 1 : la cote poe.ninja de l'objet, sans comparaison au build.
        const startQuickPoe1 = () => {
          setView({ status: "hidden" });
          setPoe1Eval({ status: "none" });
          setPoe1({ status: "loading" });
          void commands
            .getPoe1ItemInfo()
            .then((info) => run.current === id && setPoe1({ status: "ready", info }))
            .catch(
              (error: unknown) =>
                run.current === id && setPoe1({ status: "error", message: isAppError(error) ? error.message : String(error) }),
            );
        };
        const startQuickPoe2 = () => {
        const vue = quickPriceView(item);
        setView(vue);
        if (tradable(item)) return priceCheck(false, vue);
        // Monnaies, gemmes… : la cote du marché, comme après un Ctrl+C ; une monnaie qu'il ne
        // cote pas passe ensuite par le trade.
        void runCopilot(
          item,
          { overlayState: commands.getOverlayState, evaluate: commands.evaluateItem, price: commands.estimatePrice },
          (v) => run.current === id && setView(v),
        ).then((v) => {
          if (run.current === id && tradeFallback(item) && v.status === "ready" && v.pricing === "unpriced") priceCheck(false, v);
        });
        };
      }),
      on.itemUnrecognized((error) => {
        run.current++;
        setWaystone(null);
        setUniques(null);
        setTarget(null);
        setForge(null);
        setForgePoe1(null);
        setPoe1(null);
        setCompare(null);
        setView({ status: "unrecognized", error });
      }),
      on.overlayHidden(() => {
        run.current++;
        setWaystone(null);
        setUniques(null);
        setTarget(null);
        setForge(null);
        setForgePoe1(null);
        setPoe1(null);
        setCompare(null);
        setView({ status: "hidden" });
      }),
      on.upgradeSearchRequested(() => openSearch()),
      on.priceCheckRequested(() => priceCheck()),
    ];
    return () => unlisten.forEach((p) => void p.then((f) => f()));
  }, []);

  // La fenêtre épouse le panneau : aucune zone transparente ne vole les clics au jeu.
  // Elle suit chaque changement de contenu (cote Alt+D, liste des mods…). Pas de
  // barres de défilement : un débord d'une fraction de pixel les faisait
  // apparaître, et leur largeur faisait déborder le panneau à son tour. Le
  // défilement vertical ne revient que si le panneau dépasse la hauteur de l'écran.
  useLayoutEffect(() => {
    if (!isTauri() || !panel.current) return;
    const el = panel.current;
    const root = document.documentElement;
    root.style.overflow = "hidden";
    const observer = new ResizeObserver(() => {
      const r = el.getBoundingClientRect();
      if (r.width <= 0 || r.height <= 0) return;
      void commands
        .fitOverlay(r.width, r.height)
        .then((clamped) => {
          root.style.overflowY = clamped ? "auto" : "hidden";
        })
        .catch(() => undefined);
    });
    observer.observe(el);
    return () => observer.disconnect();
  }, []);

  const showCompare =
    compare !== null && (compare.reference !== null || locked !== null) && !forge && !forgePoe1 && (poe1 !== null || view.status === "ready");

  return (
    <div ref={panel} className="relative inline-block">
      {(view.status !== "hidden" || forge || forgePoe1 || poe1) && (
        // Le bord du haut (dans la marge du panneau) sert de poignée. Glisser un
        // overlay non épinglé l'épingle à sa nouvelle place, retenue pour la suite.
        <div
          className="group absolute inset-x-0 top-0 z-10 flex h-2.5 cursor-move justify-center"
          title={affichage.pinned ? t("Glisser pour déplacer l'overlay épinglé") : t("Glisser pour déplacer l'overlay (il reste à cette place)")}
          onMouseDown={(e) => {
            if (e.button !== 0 || !isTauri()) return;
            const epingle = affichage.pinned;
            void getCurrentWindow()
              .startDragging()
              .then(() => (epingle ? undefined : commands.setOverlayPinned(true).then((s) => s.overlay && setAffichage(s.overlay))))
              .catch(() => undefined);
          }}
        >
          <span className="mt-1 h-0.5 w-8 rounded-full bg-ink-600 group-hover:bg-accent" aria-hidden />
        </div>
      )}
      {measuring && !poe1 && (view.status !== "hidden" || forge) && (
        <p className="mb-1 flex items-center gap-1.5 text-[11px] text-text-subtle">
          <span className="inline-block size-1.5 rounded-full bg-signal-loss" aria-hidden />
          {t("Mesures en cours : objet enregistré")}
        </p>
      )}
      {uniques && !forge && !forgePoe1 && !poe1 && (
        <UniquesPossibles base={uniques.item.baseType} names={uniques.names} chosen={uniques.chosen} busy={tradeRunning} onPick={choisirUnique} />
      )}
      {waystone && !forge && !forgePoe1 && (waystone.game === "poe1" || !poe1) && (
        <WaystonePanel
          item={waystone.item}
          settings={waystone.settings}
          game={waystone.game}
          onToggle={(text) => changeWaystone((s) => toggleWaystone(s, text))}
          onProfile={(profile) => changeWaystone((s) => ({ ...s, profile }))}
        />
      )}
      {forgePoe1 ? (
        <ForgePoe1TipPanel
          view={forgePoe1}
          pied={pin}
          fermer={hotkeys.close}
          onClose={() => (isTauri() ? void commands.hideOverlay() : undefined)}
        />
      ) : poe1 ? (
        <Poe1Panel
          view={poe1}
          compact={affichage.compact}
          pied={pin}
          evaluation={poe1Eval}
          fermer={hotkeys.close}
          trade={hotkeys.upgradeSearch}
          onClose={() => (isTauri() ? void commands.hideOverlay() : undefined)}
          onTrade={openPoe1Trade}
        />
      ) : forge ? (
        <ForgeTipPanel view={forge} pied={pin} fermer={hotkeys.close} onClose={() => (isTauri() ? void commands.hideOverlay() : undefined)} />
      ) : (
        // Un seul bloc (demande de Max du 16/12/2026) : objet, prix, lien vers le trade,
        // annonces et message sous le prix ; mods cherchés en colonne de droite ; pied commun.
        <CopilotOverlay
          state={view}
          hotkeys={hotkeys}
          onClose={() => (isTauri() ? void commands.hideOverlay() : undefined)}
          onUpgradeSearch={openSearch}
          compact={affichage.compact}
          footerExtra={pin}
          onPriceCheck={() => priceCheck()}
          details={
            (trade || search || (view.status === "ready" && view.priceOnly && tradable(view.item) && !affichage.compact)) && (
              <CoteDetails
                trade={trade}
                view={view}
                compact={affichage.compact}
                search={search}
                onCopyWhisper={(w) =>
                  void commands
                    .copyWhisper(w)
                    .then(() => setSearch({ ok: true, text: t("Message copié : colle-le dans le chat du jeu (Entrée, Ctrl+V).") }))
                    .catch((error: unknown) => setSearch({ ok: false, text: isAppError(error) ? error.message : String(error) }))
                }
              />
            )
          }
          aside={
            trade && tradeMods && tradeMods.length > 0 ? (
              <>
              <TradeModsPanel
                mods={tradeMods}
                base={tradeBase}
                busy={tradeRunning}
                hotkey={hotkeys.priceCheck}
                onChange={changeTradeMods}
                onAnyBase={changeTradeAnyBase}
                onRun={() => priceCheck(true)}
                sellers={vendeurs}
                onSellers={changeVendeurs}
                onOpenTrade={trade ? () => void commands.openTradeListings(trade.url).catch(() => undefined) : undefined}
              />
              {editable && <ItemEditor editable={editable} edition={edition} busy={tradeRunning} onChange={changeEdition} />}
              </>
            ) : undefined
          }
        />
      )}
      {(target && !forge && !forgePoe1 && (poe1 || view.status !== "hidden")) || (search && poe1 && !forgePoe1) || showCompare ? (
        <div style={{ zoom: "var(--augur-scale)" }}>
          {target && !forge && !forgePoe1 && (poe1 || view.status !== "hidden") && (
            <TargetLine target={target} onSearch={() => openTargetSearch(target.slot)} />
          )}
          {target && !forge && !forgePoe1 && (poe1 || view.status !== "hidden") && target.status !== "reached" && !target.targetUnique && (
            <CraftProposalPanel game={poe1 ? "poe1" : "poe2"} reset={target} />
          )}
          {showCompare && compare && (
            <ComparePanel
              reference={compare.reference}
              current={compare.current}
              locked={locked}
              onLock={() => setLocked(compare.current)}
              onUnlock={() => setLocked(null)}
            />
          )}
          {search && poe1 && !forgePoe1 && (
            <p className={`mt-1 max-w-[360px] text-[11px] ${search.ok ? "text-text-subtle" : "text-signal-loss"}`}>{t(search.text)}</p>
          )}
        </div>
      ) : null}
    </div>
  );
}

/** Dernière cote trade (Alt+D) affichée. */
type TradeInfo = {
  url: string;
  total: number;
  ignored: number;
  widened: TradePriceCheck["widened"];
  minMods: number;
  totalMods: number;
  listings: TradeListing[];
  sellFast: number | null;
  staleExcluded: number;
  /** Recherches encore permises par GGG, et la durée de la fenêtre (s). */
  searchesLeft: number | null;
  searchesWindowS: number | null;
};

/**
 * Sous le prix, dans le bloc de l'overlay : lien vers les annonces du trade, détail de la
 * cote seule (annonces les moins chères, vendre vite, implicites) et message du dernier geste.
 */
function CoteDetails({
  trade,
  view,
  compact,
  search,
  onCopyWhisper,
}: {
  trade: TradeInfo | null;
  view: CopilotView;
  compact: boolean;
  search: { ok: boolean; text: string } | null;
  onCopyWhisper: (whisper: string) => void;
}) {
  const detail = view.status === "ready" && view.priceOnly && tradable(view.item) && !compact;
  return (
    <div className="mt-2 space-y-2">
      {trade && (
        <button
          type="button"
          onClick={() => void commands.openTradeListings(trade.url).catch(() => undefined)}
          className="block text-left text-[11px] text-text-subtle hover:text-text-muted"
        >
          {tn(trade.total, "{n} annonce comparable en ligne : voir sur le trade", "{n} annonces comparables en ligne : voir sur le trade")}
          {trade.ignored > 0 && ` (${tn(trade.ignored, "{n} mod non cherché", "{n} mods non cherchés")})`}
          {trade.widened === "moitieDesMods" &&
            ` · ${t("recherche élargie : au moins {min} mods sur {total}", { min: trade.minMods, total: trade.totalMods })}`}
          {trade.widened === "categorie" &&
            ` · ${t("recherche élargie : au moins {min} mods sur {total}, toutes les bases", { min: trade.minMods, total: trade.totalMods })}`}
        </button>
      )}
      {trade && trade.searchesLeft !== null && (
        <p className={`text-[11px] ${trade.searchesLeft <= 1 ? "text-signal-warn" : "text-text-subtle"}`}>
          {tn(
            trade.searchesLeft,
            "Limite du trade : encore {n} recherche permise sur {s} s",
            "Limite du trade : encore {n} recherches permises sur {s} s",
            { s: trade.searchesWindowS ?? 0 },
          )}
        </p>
      )}
      {detail && view.status === "ready" && (
        <QuickPriceDetails
          item={view.item}
          listings={trade?.listings ?? null}
          sellFast={trade?.sellFast}
          currency={view.price?.currency}
          staleExcluded={trade?.staleExcluded}
          onCopyWhisper={onCopyWhisper}
        />
      )}
      {search && <p className={`text-[11px] ${search.ok ? "text-text-subtle" : "text-signal-loss"}`}>{t(search.text)}</p>}
    </div>
  );
}

suivreLangue();

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <Overlay />
  </StrictMode>,
);
