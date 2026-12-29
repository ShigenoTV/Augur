; Crochets de l'installeur NSIS d'Augur (tauri.conf.json, bundle.windows.nsis.installerHooks).

; Désinstallation : efface le démarrage automatique (Réglages > Démarrage),
; sinon Windows chercherait encore Augur à chaque ouverture de session.
!macro NSIS_HOOK_POSTUNINSTALL
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "Augur"
!macroend
