# Contribuer à HYDROPNEU

## Préparer le poste

- Rust 1.92 ou plus récent ([rustup](https://rustup.rs)).
- Pour la version web : cible `wasm32-unknown-unknown` et [trunk](https://trunkrs.dev).

```bash
cargo run -j 4 -p hydropneu-app
```

## Contrôler avant de proposer

Aucune intégration continue n'est configurée : lancer ces commandes soi-même.

```bash
cargo fmt --all -- --check
cargo clippy -j 4 --workspace --all-targets
cargo test -j 4 --workspace -- --test-threads 4
```

Le code `unsafe` est interdit (`Cargo.toml`). Un nouveau composant de calcul doit avoir un essai comparé à une valeur connue : calcul à la main ou montage du TP.

## Compatibilité avec ElexIA

Le projet est aussi un module d'ElexIA. Garder la même édition de Rust et les mêmes versions d'`egui` et d'`eframe` (voir [docs/CADRAGE.md](docs/CADRAGE.md), § 5.3).

## Branches et commits

- Une branche par sujet, puis une PR vers `main`.
- Messages de commit en français, une phrase qui dit ce qui change.
- Ne jamais ajouter le dossier `Source/` : il contient des documents de TP.
- Les contributions sont publiées sous licence [MIT](LICENSE).
