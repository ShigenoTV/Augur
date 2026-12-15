import { fixtures } from "@augur/ui";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import type { TradeListing } from "../bridge";
import { ANNONCES_AFFICHEES, prixAnnonce, QuickPriceDetails } from "./QuickPriceDetails";

const annonce = (over: Partial<TradeListing>): TradeListing => ({
  amount: 12,
  currency: "exalted",
  exalted: 12,
  indexed: "2026-12-15T20:00:00Z",
  ilvl: 81,
  quality: 20,
  corrupted: false,
  seller: "Vendeur#42",
  ...over,
});

describe("détail de la cote seule", () => {
  it("donne l'équivalent en Exalted d'un prix dans une autre devise", () => {
    expect(prixAnnonce(annonce({})).equivalent).toBeNull();
    const div = prixAnnonce(annonce({ amount: 1.5, currency: "divine", exalted: 300 }));
    expect(div.prix).toMatch(/^1,5\s?div$/);
    expect(div.equivalent).toMatch(/^≈ 300\s?ex$/);
    expect(prixAnnonce(annonce({ currency: "inconnue", exalted: null })).equivalent).toBeNull();
  });

  it("liste les annonces lues (avec le vendeur) et les mods de l'objet", () => {
    const listings = Array.from({ length: 10 }, (_, i) => annonce({ amount: 10 + i, corrupted: i === 0 }));
    const html = renderToStaticMarkup(
      <QuickPriceDetails item={fixtures.rareBow} listings={listings} now={new Date("2026-12-15T21:00:00Z")} />,
    );
    expect(html.match(/<tr/g)).toHaveLength(ANNONCES_AFFICHEES + 1);
    expect(html.match(/il y a 1\s?h/g)).toHaveLength(ANNONCES_AFFICHEES);
    expect(html.match(/>corrompu</g)).toHaveLength(1);
    expect(html.match(/Vendeur#42/g)?.length).toBeGreaterThanOrEqual(ANNONCES_AFFICHEES);
    // Seuls les mods absents du panneau des mods cherchés : l'implicite, pas les explicites.
    const implicite = fixtures.rareBow.mods.find((m) => m.kind === "implicit")!;
    const explicite = fixtures.rareBow.mods.find((m) => m.kind === "explicit")!;
    expect(html).toContain(implicite.text);
    expect(html).not.toContain(explicite.text);
  });

  it("montre les mods même sans annonce", () => {
    const html = renderToStaticMarkup(<QuickPriceDetails item={fixtures.rareBow} listings={null} />);
    expect(html).not.toContain("<table");
    expect(html).toContain("Implicites et runes");
  });
});

describe("vente rapide, ancienneté, type de vente", () => {
  it("grise un échange en personne ancien, rend cliquable une annonce en personne", () => {
    const listings = [
      annonce({ instant: true, whisper: null }),
      annonce({ instant: false, whisper: "@Vendeur#42 Hi", stale: true }),
    ];
    const html = renderToStaticMarkup(
      <QuickPriceDetails item={fixtures.rareBow} listings={listings} sellFast={9.5} currency="exalted" staleExcluded={1} onCopyWhisper={() => {}} />,
    );
    expect(html).toMatch(/Pour vendre vite\s?:\s?9,5\s?ex/);
    expect(html.match(/opacity-45/g)).toHaveLength(1);
    expect(html.match(/cursor-pointer/g)).toHaveLength(1);
    expect(html).toContain(">Instant<");
    expect(html).toContain(">En personne<");
    expect(html).toContain("1 annonce en personne de plus de 24 h écartée du prix.");
  });
});
