# HYDROPNEU

Simulateur pédagogique de circuits hydrauliques et pneumatiques, destiné à
remplacer le logiciel Hydro+Pneu utilisé en TP (BUT GMP, conception mécanique,
S4), et à devenir le module **HYDROPNEU** d'ELEXIA (ouvert à tous les
départements). Cible : web, macOS, Linux et Windows à partir d'un seul code,
Rust + egui (même version qu'ELEXIA), interface dans le style de SolidCraft.

Cadrage complet : [docs/CADRAGE.md](docs/CADRAGE.md) (fonctionnalités, moteur
de calcul, couplage avec ELEN et ENER, interface, stack, intégration).

## État

Étape 1 (squelette) : fenêtre au style SolidCraft (onglets de documents, ruban,
navigateur, propriétés, schéma), montage 1 du TP dessiné en symboles ISO 1219,
insertion / déplacement / rotation / suppression / annuler, manœuvre du
distributeur au clic. **Pas encore de simulation** (étape 3).

## Organisation

| Crate | Rôle |
|---|---|
| `hydropneu-core` | modèle de circuit, catalogue, calculs de référence, futur solveur (aucune dépendance d'interface) |
| `hydropneu-symbols` | symboles ISO 1219 en primitives vectorielles |
| `hydropneu-format` | fichiers `.hpn` (JSON) ; import `.h+p` à venir |
| `hydropneu-ui` | thèmes et éléments d'interface au style SolidCraft, sur egui |
| `hydropneu-app` | application (bureau + web), point d'entrée du module pour ELEXIA |
| `elexia-cosim` | co-simulation avec ELEN / ENER : ports, trait `CoSimEngine`, orchestrateur |

## Développement

Sur cette machine, borner le parallélisme (`-j 4`, `--test-threads 4`).

```bash
cargo run -j 4 -p hydropneu-app                    # application de bureau
cargo test -j 4 --workspace -- --test-threads 4    # tous les essais
cargo clippy -j 4 --workspace --all-targets
cargo fmt --all

# version web (cible wasm32-unknown-unknown et trunk installés)
cd crates/hydropneu-app && trunk serve --port 5179
```

Le dossier `Source/` contient les documents de référence (sujet du TP,
montages `.h+p`, corrigés) ; il n'est pas suivi par git.
