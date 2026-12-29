import { StatePanel, t } from "@augur/ui";
import { useEffect, useState } from "react";
import { commands, isAppError, isTauri, on, type CharacterInfo, type Game } from "../bridge";
import { describeSkill, describeTargetSkill } from "./character";
import { ErreurChargement } from "./retours";

/**
 * Personnage du joueur du jeu actif : import d'un code d'export Path of Building
 * (PoE 2 ou PoE 1). Le code est collé à la main ; Augur ne télécharge rien.
 * `target` : le personnage cible (build visé), pour la carte Écart, l'overlay et Alt+U.
 */
export function CharacterCard({ game = "poe2", target = false }: { game?: Game; target?: boolean }) {
  const poe1 = game === "poe1";
  const api = target
    ? { get: commands.getTarget, import: commands.importTargetCode, clear: commands.clearTarget, changed: on.targetChanged }
    : { get: commands.getCharacter, import: commands.importPobCode, clear: commands.clearCharacter, changed: on.characterChanged };
  const [info, setInfo] = useState<CharacterInfo | null>(null);
  const [editing, setEditing] = useState(false);
  const [code, setCode] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [erreurChargement, setErreurChargement] = useState<string | null>(null);

  const charger = () => {
    setErreurChargement(null);
    void api
      .get()
      .then(setInfo)
      .catch((e: unknown) => setErreurChargement(isAppError(e) ? e.message : String(e)));
  };

  useEffect(() => {
    if (!isTauri()) return;
    charger();
    const unlisten = api.changed(setInfo);
    return () => void unlisten.then((f) => f());
    // `target` ne change pas pendant la vie de la carte.
  }, []);

  async function importCode() {
    setError(null);
    if (!isTauri()) {
      setError(t("L'import fonctionne dans l'application."));
      return;
    }
    setBusy(true);
    try {
      setInfo(await api.import(code));
      setCode("");
      setEditing(false);
    } catch (err) {
      setError(isAppError(err) ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  }

  async function chooseSkill(value: string) {
    setError(null);
    const [group = 0, index = 0] = value.split(":").map(Number);
    try {
      setInfo(await commands.setMainSkill(value === "auto" ? null : { group, index }));
    } catch (err) {
      setError(isAppError(err) ? err.message : String(err));
    }
  }

  async function clear() {
    setError(null);
    try {
      await api.clear();
      setInfo(null);
    } catch (err) {
      setError(isAppError(err) ? err.message : String(err));
    }
  }

  const btn = "rounded-chip px-3 py-1.5 text-sm font-semibold";
  const showForm = editing || !info;

  return (
    <div className="space-y-3 text-sm">
      {info && (
        <div className="space-y-1">
          <p>
            {t("{classe} niveau {niveau}", { classe: info.summary.class, niveau: info.summary.level })}
          </p>
          <p className="text-text-muted">{target ? describeTargetSkill(info) : describeSkill(info)}</p>
          {!poe1 && !target && (info.skills?.length ?? 0) > 1 && (
            <label className="flex flex-wrap items-center gap-2 text-xs text-text-subtle">
              {t("DPS calculé sur")}
              <select
                value={
                  info.skillChosen
                    ? (() => {
                        const s = info.skills?.find((k) => k.selected);
                        return s ? `${s.group}:${s.index}` : "auto";
                      })()
                    : "auto"
                }
                onChange={(e) => void chooseSkill(e.target.value)}
                className="rounded-chip border border-ink-700 bg-ink-950 px-2 py-1 text-xs text-text-primary"
              >
                <option value="auto">{t("Automatique (compétence principale du build)")}</option>
                {info.skills?.map((s) => {
                  const twice = (info.skills ?? []).filter((k) => k.name === s.name).length > 1;
                  return (
                    <option key={`${s.group}:${s.index}`} value={`${s.group}:${s.index}`}>
                      {twice
                        ? t("{nom} niveau {niveau} (groupe {groupe})", { nom: s.name, niveau: s.level, groupe: s.group + 1 })
                        : t("{nom} niveau {niveau}", { nom: s.name, niveau: s.level })}
                    </option>
                  );
                })}
              </select>
            </label>
          )}
          {info.supports.length > 0 && (
            <p className="text-xs text-text-subtle">{t("Supports : {liste}", { liste: info.supports.join(", ") })}</p>
          )}
          <p className="text-xs text-text-subtle">
            {t("{objets} objets équipés, {passifs} passifs", { objets: info.equippedSlots.length, passifs: info.passives })}
          </p>
          {poe1 && !target && (
            <p className="text-xs text-text-subtle">
              {t("PoE 1 : Path of Building tourne dans Augur. Ctrl+C sur un objet en jeu dit s'il est mieux que le tien (DPS, EHP, vie, résistances).")}
            </p>
          )}
          {!poe1 && !target && !info.skillSupported && (
            <p className="text-xs text-signal-loss">
              {t("Augur ne calcule que les compétences qui infligent des dégâts (sorts, attaques, minions) : le gain de DPS ne sera pas affiché pour cette compétence.")}
            </p>
          )}
          {!editing && (
            <div className="flex gap-2 pt-1">
              <button
                type="button"
                onClick={() => setEditing(true)}
                className={`${btn} border border-ink-600 text-text-primary hover:bg-ink-800`}
              >
                {t("Changer")}
              </button>
              <button
                type="button"
                onClick={() => void clear()}
                className={`${btn} text-text-subtle hover:text-text-muted`}
              >
                {t("Oublier")}
              </button>
            </div>
          )}
        </div>
      )}

      {showForm && (
        <div className="space-y-2">
          {target && (
            <p className="text-xs text-text-subtle">
              {t("Le build que tu vises (le tien plus tard, ou celui d'un guide). Augur te montre l'écart avec ton personnage actuel et, en jeu, si un objet copié t'en rapproche.")}
            </p>
          )}
          <p className="text-xs text-text-subtle">
            {t("Dans Path of Building {jeu} : Import/Export Build > Generate > Copy, puis colle le code ici. Sur pobb.in, utilise le bouton de copie du code (pas le lien).", { jeu: poe1 ? "(PoE 1)" : "PoE 2" })}
          </p>
          <textarea
            value={code}
            onChange={(e) => setCode(e.target.value)}
            placeholder={t("Code Path of Building (eNrt…)")}
            className="h-20 w-full resize-none rounded-chip border border-ink-700 bg-ink-950 p-2 font-mono text-xs text-text-primary placeholder:text-text-subtle"
          />
          <div className="flex gap-2">
            <button
              type="button"
              onClick={() => void importCode()}
              disabled={!code.trim() || busy}
              className={`${btn} bg-accent text-accent-ink hover:bg-accent-strong disabled:opacity-50`}
            >
              {t("Importer")}
            </button>
            {info && (
              <button
                type="button"
                onClick={() => {
                  setEditing(false);
                  setError(null);
                }}
                className={`${btn} text-text-subtle hover:text-text-muted`}
              >
                {t("Annuler")}
              </button>
            )}
          </div>
        </div>
      )}

      {erreurChargement && (
        <ErreurChargement message={t("Personnage non relu : {raison}", { raison: erreurChargement })} onRetry={charger} />
      )}
      {error && (
        <StatePanel icon="alert" title={t("Import refusé")} variant="warn">
          {t(error)}
        </StatePanel>
      )}
    </div>
  );
}
