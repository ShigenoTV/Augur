# Commandes de chat sur une touche (PoE 2 et PoE 1)

Réglages > « Commandes de chat » : une touche choisie par le joueur envoie une commande dans le
chat du jeu (« /hideout », « /exit », « /invite @last »…), comme Exiled Exchange 2. Choix de Max
du 18/12/2026.

- Cœur : `apps/desktop/src-tauri/src/chat_commands.rs` ; réglage `chatCommands` de
  `settings.json` ; commande `set_chat_commands` ; carte `ChatCommandsCard`
  (`apps/desktop/src/index/SettingsCards.tsx`).

## Différences avec Exiled Exchange 2

- **Aucune touche par défaut.** EE2 met « /hideout » sur F5 et « /exit » sur F9, ce qui renvoie
  au refuge sans qu'on s'y attende. Augur propose les mêmes six commandes, sans touche.
- Pas de « restauration du dernier message » après l'envoi (EE2 rouvre le chat et remonte
  l'historique) : un appui ne fait que la commande.
- Les touches ne sont prises que lorsque le jeu est au premier plan (suivi toutes les 150 ms,
  avec la touche de cote) ; elles restent libres dans les autres applis.

## Envoi

1. Le texte est mis dans le presse-papier (l'ancien contenu est gardé).
2. Entrée ouvre le chat ; un texte sans préfixe de canal (`/`, `@`, `#`, `%`, `$`, `&`) vide
   d'abord la ligne (Ctrl+A) ; Ctrl+V colle ; Entrée envoie si « Envoyer » est coché.
3. `@last ty` : Ctrl+Entrée (chat adressé au dernier message privé), puis « ty ».
   `/invite @last` : Ctrl+Entrée, Début, Suppr (retire le « @ » devant le nom), puis « /invite ».
4. 300 ms plus tard, l'ancien presse-papier est remis. Pendant 1,5 s, la surveillance du
   presse-papier ignore ces changements (pas d'overlay « objet non reconnu »).

Les touches Alt, Maj et Ctrl tenues pour le raccourci sont relâchées le temps de l'envoi puis
remises, comme pour la cote seule.

## Règles GGG

Une macro est permise si le joueur la lance, qu'elle a une seule fonction et ne fait qu'une action
serveur (https://www.pathofexile.com/developer/docs). Un appui = une commande = un message.
Jamais d'enchaînement de commandes (EE2 le refuse aussi), de répétition ni de minuterie.

## Vérifications

- Texte non vide, une ligne, 200 caractères au plus ; 12 commandes au plus.
- Touche lisible, pas une touche du jeu ou de Windows (Ctrl+C, Alt+F4…), pas une lettre seule,
  et différente des autres commandes et des raccourcis de l'overlay (Échap, Alt+U, Ctrl+D).
