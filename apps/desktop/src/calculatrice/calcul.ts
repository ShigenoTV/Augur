/**
 * Moteur de la calculatrice en jeu : + − × ÷, parenthèses, virgule ou point décimal.
 * Analyse à la main (pas d'`eval`) : seuls des nombres et ces opérateurs sont acceptés.
 */

export type Resultat = { ok: true; valeur: number } | { ok: false; erreur: string };

type Jeton = { genre: "nombre"; valeur: number } | { genre: "op"; op: "+" | "-" | "*" | "/" } | { genre: "(" } | { genre: ")" };

const OPERATEURS: Record<string, "+" | "-" | "*" | "/"> = {
  "+": "+",
  "-": "-",
  "−": "-",
  "–": "-",
  "*": "*",
  "×": "*",
  x: "*",
  X: "*",
  "/": "/",
  "÷": "/",
  ":": "/",
};

function decouper(texte: string): Jeton[] | string {
  const jetons: Jeton[] = [];
  let i = 0;
  while (i < texte.length) {
    const c = texte[i]!;
    if (/\s/.test(c)) {
      i++;
      continue;
    }
    if (/[0-9.,]/.test(c)) {
      let j = i;
      while (j < texte.length && /[0-9.,]/.test(texte[j]!)) j++;
      const brut = texte.slice(i, j).replace(",", ".");
      if ((brut.match(/[.,]/g) ?? []).length > 1 || brut === ".") return "Nombre illisible";
      jetons.push({ genre: "nombre", valeur: Number(brut) });
      i = j;
      continue;
    }
    const op = OPERATEURS[c];
    if (op) {
      jetons.push({ genre: "op", op });
    } else if (c === "(" || c === ")") {
      jetons.push({ genre: c });
    } else {
      return "Caractère non permis";
    }
    i++;
  }
  return jetons;
}

class Analyse {
  private i = 0;
  constructor(private readonly jetons: Jeton[]) {}

  private voir(): Jeton | undefined {
    return this.jetons[this.i];
  }

  /** Somme : terme (± terme)*. */
  somme(): number {
    let v = this.produit();
    for (let j = this.voir(); j?.genre === "op" && (j.op === "+" || j.op === "-"); j = this.voir()) {
      this.i++;
      const d = this.produit();
      v = j.op === "+" ? v + d : v - d;
    }
    return v;
  }

  /** Produit : facteur (×÷ facteur)*, et « 2(3) » ou « (2)(3) » comme une multiplication. */
  produit(): number {
    let v = this.facteur();
    for (;;) {
      const j = this.voir();
      if (j?.genre === "op" && (j.op === "*" || j.op === "/")) {
        this.i++;
        const d = this.facteur();
        if (j.op === "/" && d === 0) throw new Error("Division par zéro");
        v = j.op === "*" ? v * d : v / d;
      } else if (j?.genre === "(" || j?.genre === "nombre") {
        v *= this.facteur();
      } else {
        return v;
      }
    }
  }

  facteur(): number {
    const j = this.voir();
    if (!j) throw new Error("Calcul incomplet");
    if (j.genre === "op" && (j.op === "-" || j.op === "+")) {
      this.i++;
      const v = this.facteur();
      return j.op === "-" ? -v : v;
    }
    if (j.genre === "nombre") {
      this.i++;
      return j.valeur;
    }
    if (j.genre === "(") {
      this.i++;
      const v = this.somme();
      // Parenthèse non fermée en fin de calcul : fermée d'office.
      if (this.voir()?.genre === ")") this.i++;
      else if (this.voir()) throw new Error("Parenthèse manquante");
      return v;
    }
    throw new Error("Calcul incomplet");
  }

  fin(): boolean {
    return this.i >= this.jetons.length;
  }
}

/** Valeur du calcul, ou l'erreur à afficher. Texte vide : `null`. */
export function calculer(texte: string): Resultat | null {
  if (texte.trim() === "") return null;
  const jetons = decouper(texte);
  if (typeof jetons === "string") return { ok: false, erreur: jetons };
  const a = new Analyse(jetons);
  try {
    const valeur = a.somme();
    if (!a.fin()) return { ok: false, erreur: "Parenthèse en trop" };
    if (!Number.isFinite(valeur)) return { ok: false, erreur: "Résultat trop grand" };
    return { ok: true, valeur };
  } catch (e) {
    return { ok: false, erreur: e instanceof Error ? e.message : String(e) };
  }
}

/** Arrondi d'affichage : 4 décimales au plus sous 1 000, 2 au-delà (les cours restent lisibles). */
function arrondir(v: number): number {
  const d = Math.abs(v) >= 1000 ? 2 : 4;
  const r = Math.round(v * 10 ** d) / 10 ** d;
  return Object.is(r, -0) ? 0 : r;
}

/** Résultat affiché, groupé selon la langue (« 1 234,5 » ou « 1,234.5 »). */
export function afficher(v: number, locale: string): string {
  const d = Math.abs(v) >= 1000 ? 2 : 4;
  return arrondir(v).toLocaleString(locale, { maximumFractionDigits: d });
}

/** Nombre réinséré dans le calcul : sans séparateur de milliers, virgule en français. */
export function enSaisie(v: number, locale: string): string {
  const s = String(arrondir(v));
  return locale.startsWith("fr") ? s.replace(".", ",") : s;
}

/** Un nombre (cours d'une devise, résultat repris) ajouté au calcul : « 3 » puis 512 donne « 3×512 ». */
export function inserer(calcul: string, nombre: string): string {
  const avant = calcul.trimEnd();
  if (avant === "") return nombre;
  return /[0-9.,)]$/.test(avant) ? `${avant}×${nombre}` : `${avant}${nombre}`;
}

/** Touche de la calculatrice : ajout au calcul, avec un seul opérateur de suite. */
export function taper(calcul: string, touche: string): string {
  const op = OPERATEURS[touche];
  if (op && touche !== "x" && touche !== "X") {
    const symbole = { "+": "+", "-": "−", "*": "×", "/": "÷" }[op];
    // Un opérateur remplace le précédent (sauf le moins d'un nombre négatif après « × » ou « ÷ »).
    if (/[+−×÷]$/.test(calcul) && !(symbole === "−" && /[×÷]$/.test(calcul))) return calcul.slice(0, -1) + symbole;
    return calcul + symbole;
  }
  if (touche === "," || touche === ".") {
    const dernier = calcul.match(/[0-9.,]*$/)?.[0] ?? "";
    if (/[.,]/.test(dernier)) return calcul;
    return calcul + (dernier === "" ? "0," : ",");
  }
  return calcul + touche;
}
