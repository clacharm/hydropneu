---
nom: HYDROPNEU
resume: Simulateur pédagogique de circuits hydrauliques et pneumatiques, sur bureau et web, pour les TP de BUT GMP ; aussi module d'ElexIA.
categorie: enseignement
etat: en développement
niveau: 2
version: 0.1.0
prochaine_etape: Ajouter pre-commit et une intégration continue, demandés pour un dépôt public ; pas de prochain lot écrit dans le dépôt.
verifie_le: 2026-12-31
---

# HYDROPNEU : fiche d'état

## À quoi il sert

HYDROPNEU doit remplacer le logiciel Hydro+Pneu utilisé en TP (BUT GMP, conception mécanique, semestre 4). On y trace un montage avec des symboles ISO 1219, on le simule, on relève des courbes et on sort un compte rendu PDF. Il ouvre les anciens fichiers `.h+p`.

C'est aussi le module HYDROPNEU d'ElexIA. Le besoin, le modèle de calcul et ce qui est hors périmètre sont dans [CADRAGE.md](CADRAGE.md).

## Où il en est

**Fait** : hydraulique, pneumatique (ISO 6358), commande électrique par contacts et relais, courbes et export CSV, compte rendu PDF, exemples fournis. Les valeurs du TP1 sont retrouvées à ±2 % d'après le README. Derniers ajouts, les 25 et 26/12/2026 : bloc de charge au bout d'un vérin, zoom, trois exemples d'électrohydraulique. Le 31/12/2026 : espaces de travail Électrohydraulique et Électropneumatique, commande tout ou rien ; relais temporisé au travail ou au repos.

**En cours** : branche `mac/relais-temporise` (relais temporisé et son exemple), à relire et à fusionner.

**Reste à faire** : voir les questions ouvertes et les étapes de [CADRAGE.md](CADRAGE.md), § 6 et 7. Certaines sont déjà réalisées.

## Technique

Rust 1.92 et egui 0.33, comme ElexIA. Six paquets dans `crates/` :

- `hydropneu-core` : modèle, catalogue et calcul ;
- `hydropneu-symbols`, `hydropneu-format`, `hydropneu-ui` : symboles, fichiers, interface ;
- `hydropneu-app` : application de bureau et web, point d'entrée pour ElexIA ;
- `elexia-cosim` : co-simulation avec d'autres modules d'ElexIA.

## Lancer et tester

```bash
cargo run -j 4 -p hydropneu-app
cargo test -j 4 --workspace -- --test-threads 4
cargo clippy -j 4 --workspace --all-targets
cd crates/hydropneu-app && trunk serve --port 5179     # version web
```

## Dépôts et mise en service

- **GitHub `clacharm/hydropneu`** (public), branche `main` : seul dépôt distant. Les branches `mac/…` sont déjà fusionnées.
- ElexIA l'utilise par une dépendance Git figée sur un commit : une nouveauté n'arrive dans ElexIA qu'après la mise à jour de ce commit. Au 28/12/2026, c'est la tête de `main` (`a0b26c3`).
- Pas de paquet ni de version publiés à part. La diffusion passe par ElexIA.

## Documents

| Document | Présent |
|---|---|
| README | oui, [README.md](../README.md) |
| CHANGELOG | oui, [CHANGELOG.md](../CHANGELOG.md) |
| CONTRIBUTING | oui, [CONTRIBUTING.md](../CONTRIBUTING.md) |
| LICENSE | oui, MIT, [LICENSE](../LICENSE) |

## Points à surveiller

- Dépôt public sans contrôle automatique : ni pre-commit, ni intégration continue (relevé du 23/12/2026).
- Aucune étiquette Git ; la version est restée 0.1.0 depuis le début.
- Le dossier `Source/` (sujets et corrigés de TP) reste hors de Git : ne pas l'ajouter.

## Historique de la fiche

- 2026-12-28 : création.
- 2026-12-31 : espaces de travail électriques, relais temporisé.
