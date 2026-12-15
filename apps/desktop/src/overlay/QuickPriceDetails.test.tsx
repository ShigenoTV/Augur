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
    expect(html).toContain(fixtures.rareBow.mods[0]!.text);
  });

  it("montre les mods même sans annonce", () => {
    const html = renderToStaticMarkup(<QuickPriceDetails item={fixtures.rareBow} listings={null} />);
    expect(html).not.toContain("<table");
    expect(html).toContain("Objet coté");
  });
});
