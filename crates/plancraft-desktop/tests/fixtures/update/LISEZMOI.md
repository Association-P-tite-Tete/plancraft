Clé de TEST des mises à jour (S25.8), générée pour les tests seulement : la clé privée n'est pas
gardée. `test.pub.b64` = clé publique minisign encodée en base64 (forme de
`plugins.updater.pubkey`) ; `package.sig.b64` = signature de `package.bin` par cette clé ;
`package.other.sig.b64` = signature par une autre clé (doit être refusée). Ne jamais mettre
cette clé dans `tauri.conf.json`.
