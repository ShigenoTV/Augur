# Calculatrice en jeu (PoE 2 et PoE 1)

Demande d'un joueur de la bêta, choix de Max du 19/12/2026 : une calculatrice simple (+ − × ÷,
parenthèses) dans **un overlay à elle**, pour faire ses calculs devant le marché (« on me propose
3,27, je peux revendre 7,23 »), avec un bouton qui insère le cours d'une devise dans le calcul.

- Fenêtre `calculator` (`apps/desktop/calculator.html`, `apps/desktop/src/calculatrice/`),
  pilotée par `apps/desktop/src-tauri/src/calculator.rs`.
- Moteur : `src/calculatrice/calcul.ts` (analyse à la main, jamais d'`eval`) et ses tests.
- Cours : `poe2_core::calculatrice::cours_en` sur la page des devises de la ligue des Réglages.

## Ouvrir, fermer, déplacer

- Raccourci **Alt+C** par défaut (Réglages > Raccourcis, ligne « Ouvrir ou fermer la
  calculatrice »). Un appui ouvre ou ferme, rien d'autre. La touche n'est prise que si le jeu est
  au premier plan ou la calculatrice ouverte. Une commande de chat déjà posée sur cette touche
  (réglages d'avant) reste prioritaire ; Réglages refuse ensuite de mettre les deux sur la même.
- Bouton calculatrice (icône) dans le pied de l'overlay, à côté d'« épingler ».
- Elle reste ouverte jusqu'à ✕ ou au raccourci (Échap ne la ferme pas), et se glisse par sa barre
  de titre ; sa place est retenue (`overlay.calculatorPosition` dans `settings.json`).
- Sa taille suit le réglage « taille » de l'overlay.

## Souris et clavier

- Comme l'overlay, la fenêtre ne prend pas le focus : les touches à l'écran se cliquent sans
  quitter le jeu.
- Clic sur l'affichage : la fenêtre prend le focus (saisie au clavier : chiffres, `+ - * / x`,
  `( )`, virgule ou point, Entrée ou `=`, Retour arrière, `c` ou Suppr pour effacer). Elle rend le
  focus au jeu sur Échap (même quand l'overlay est ouvert et prend Échap), quand le joueur clique
  ailleurs, ou à la fermeture.
- Les trois derniers calculs restent affichés ; un clic reprend le résultat.

## Cours du marché

- PoE 2 : échange de devises officiel de GGG, poe.ninja en secours (même page que la cote trade,
  avec la règle des écarts à plus de ×2). Valeurs en Exalted, affichables en Divine ou en Chaos.
- PoE 1 : page des devises de poe.ninja, en Chaos ou en Divine.
- Huit devises courantes affichées, les autres sous « toutes ».
- Bouton « actualiser » (↻, avec l'heure du dernier relevé) : la page poe.ninja gardée 30 min en
  mémoire est retéléchargée ; l'échange officiel est publié heure par heure, Augur prend la
  dernière heure publiée. Les cours sont aussi relus à chaque ouverture. Un clic insère la
  valeur de 1 devise dans l'unité choisie : après un nombre, elle est multipliée (« 3 » puis
  Divine donne « 3×512 »). Aucune source n'est affichée dans l'appli.
