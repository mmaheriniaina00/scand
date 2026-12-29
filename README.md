# scand

Application Linux pour télécharger des chapitres de scans et les ranger en CBZ.
Écrite en Rust, Tauri 2 et React.

Sites pris en charge : anime-sama, scan-vf.net, lelscan.net (anciennement lelscans.net).

## Développer

Prérequis : Rust, Node, pnpm et les [dépendances système de Tauri](https://tauri.app/start/prerequisites/#linux).

```sh
pnpm install
pnpm tauri dev      # lancer l'application
pnpm tauri build    # créer les paquets
```

Tests, depuis `src-tauri/` :

```sh
cargo test                # sans réseau
cargo test -- --ignored   # contre les vrais sites, pour repérer un changement de leur part
```

## Organisation

- `src-tauri/src/sites.rs` : lecture des URLs et des pages de chaque site
- `src-tauri/src/download.rs` : téléchargement, reprise, annulation
- `src-tauri/src/files.rs` : noms de fichiers et CBZ (`One Piece/One Piece c0012.cbz`)
- `src-tauri/src/store.rs` : réglages et bibliothèque (`~/.config/app.scand.desktop/library.json`)
- `src/` : interface React

## Licence

[MIT](LICENSE)
