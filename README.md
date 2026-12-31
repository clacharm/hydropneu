# HYDROPNEU

Simulateur pédagogique de circuits hydrauliques et pneumatiques, destiné à
remplacer le logiciel Hydro+Pneu utilisé en TP (BUT GMP, conception mécanique,
S4), et à devenir le module **HYDROPNEU** d'ELEXIA (ouvert à tous les
départements). Cible : web, macOS, Linux et Windows à partir d'un seul code,
Rust + egui (même version qu'ELEXIA), interface dans le style de SolidCraft.

Cadrage complet : [docs/CADRAGE.md](docs/CADRAGE.md) (fonctionnalités, moteur
de calcul, couplage avec ELEN et ENER, interface, stack, intégration).

## État

Étapes 1 et 2 : fenêtre au style SolidCraft (onglets de documents, ruban,
navigateur, propriétés, schéma), symboles ISO 1219 des composants du TP1,
insertion / déplacement / rotation / retournement / suppression / annuler,
manœuvre des distributeurs au clic. Ouverture des montages `.hpn` et des
fichiers Hydro+Pneu `.h+p` (menu, Ctrl O ou glisser-déposer), enregistrement
`.hpn`, export du schéma en SVG.

Tracer une conduite : glisser d'un orifice libre (petit cercle) vers un autre,
ou vers une conduite pour la piquer (un T est posé). Cliquer une conduite la
sélectionne (Suppr pour l'effacer).

Étape 3 : simulation (onglet Simulation ou barre flottante, Espace pour
démarrer / mettre en pause). Les distributeurs se manœuvrent au clic pendant
la simulation ; conduites colorées selon la pression, tiges animées, mesures
(pressions, débits, position et vitesse de tige) dans le panneau Propriétés
du composant sélectionné. Pendant la simulation, survoler une conduite affiche sa pression et son
débit (avec le sens) ; manomètres et débitmètres (famille Mesure) affichent
leur valeur à côté du symbole. À l'import d'un `.h+p`, les appareils de
mesure sont posés sur la conduite la plus proche (T pour un manomètre, en
ligne pour un débitmètre).

Les grandeurs communes du calcul (huile, coefficient de débit, sections
internes des clapets, frottements, pas de calcul) se règlent dans
Simulation → Paramètres du calcul et sont enregistrées avec le montage.
Valeurs du TP1 retrouvées à ±2 %
(`cargo test -j 4 -p hydropneu-core sim`).

Matériel complémentaire : pompe à cylindrée variable (réglage en %,
compensateur de pression facultatif), valve d'équilibrage (charge motrice
retenue, ouverture aidée par un pilotage X), diviseur de débit à
engrenages, vérin rotatif (angle, couple), robinet d'arrêt à ouverture
réglable, distributeur 4/3 à pilotage hydraulique (orifices X et Y),
tachymètre et wattmètre. Exemples hydrauliques 2 à 5 dans Fichier → Ouvrir
un exemple.

Courbes (onglet Mesures) : un relevé par milliseconde, zoom, curseurs A et B,
moyenne, pente, temps de réponse à 5 %, temps de montée, plein écran, export
CSV ; compte rendu PDF (schéma, réglages, valeurs, courbes) depuis le menu
Fichier.

### Pneumatique

Choisir l'espace de travail **Pneumatique** (carte en haut à gauche, ou
recherche « Espace de travail ») : le ruban propose alors source d'air, FRL
(filtre, régulateur à décharge, lubrificateur), distributeurs 3/2 et 5/2
(bouton-poussoir, levier, pédale, galet, pilotage, ressort), réducteur de
débit unidirectionnel, vérins simple et double effet, cellules OU et ET,
silencieux ; dans les menus des groupes : distributeur 5/3 (trois
centres), étrangleur, réservoir d'air, soupape d'échappement rapide,
générateur de vide et ventouse. Un échappement laissé libre débouche à l'air libre (petit
triangle). L'air et l'huile ne se raccordent pas.

Calcul : l'air est un gaz parfait à 20 °C, chaque orifice suit la norme
ISO 6358 (débit sonique puis subsonique), les débits sont affichés en L/min
normaux. Un distributeur piloté bascule au-dessus de 2 bar ; un galet est
actionné par la tige du vérin choisi dans ses propriétés, tige rentrée (a0)
ou sortie (a1). Les propriétés d'un vérin donnent ses efforts théoriques
sous la pression du réseau, celles d'un réducteur son débit étranglé.

Exemples (Fichier → Ouvrir un exemple) : commande directe avec vitesse
réglée à l'échappement, commande bimanuelle (cellule ET), aller-retour
semi-automatique A+ A− avec capteurs a0 et a1, cycle continu temporisé,
séquences A+ B+ A− B− et A+ B+ B− A− (galets escamotables). Valeurs vérifiées contre le
calcul à la main (`cargo test -j 4 -p hydropneu-core air_tests`).

### Charge d'un vérin

**Charge** (groupe Actionneurs) se pose au bout d'une tige et la suit ;
glissée plus loin, elle se détache. Cinq types : masse (poids selon
l'orientation du vérin), effort constant (négatif : il tire la tige),
ressort (F₀ + k · x), pièce à serrer (rien avant le contact, puis très
raide) et courbe effort-position par points. L'effort se règle pendant la
simulation, s'affiche à côté du bloc et se trace avec les autres mesures.
La masse réglable dans le vérin reste possible ; les deux s'ajoutent. La
charge se déplace à l'arrêt ; en marche, elle suit la tige.

### Couleurs des liaisons

À l'arrêt, chaque énergie a sa couleur et sa forme d'extrémité : huile en
rouge brique avec un disque plein, air en vert d'eau avec un cercle creux,
électricité en violet avec un carré. Les orifices encore libres ont les
mêmes formes, en rouge. L'export SVG reprend ces couleurs. En simulation,
la couleur montre la pression, ou le potentiel d'un fil.

### Commande électrique

Deux espaces de travail lui sont consacrés : **Électrohydraulique** et
**Électropneumatique** (carte en haut à gauche, ou recherche « Espace de
travail »). Ils gardent le fluide, les réglages et le calcul de
l'hydraulique ou de la pneumatique ; en plus, les composants électriques
sont sous la main (onglet Électricité ouvert d'emblée, avec distributeurs et
actionneurs à côté ; sur un écran large, tout tient dans l'onglet Schéma), et
un distributeur se pose avec des électroaimants : rappel par ressort à deux
positions, centrage par ressorts à trois. Commande tout ou rien seulement :
ni distributeur proportionnel, ni servovalve.

L'onglet **Électricité** du ruban (dans tous les espaces de travail) pose
une alimentation 24 V, des boutons-poussoirs et interrupteurs (contact à
fermeture NO ou à ouverture NF), des relais (bobine K, et contacts qui
désignent leur bobine), des fins de course électriques (actionnés par la
tige d'un vérin, comme un galet), un pressostat (seuil réglable, piqué sur
une conduite), des bobines Y et un voyant. Le relais temporisé est dans
le menu du groupe (flèche à côté de « Électricité »). Une bobine Y désigne un
distributeur et un côté : la commande de ce côté devient un électroaimant.
Une borne reçoit plusieurs fils.

En simulation, la logique des contacts est recalculée à chaque pas
(relais jusqu'à stabilité) avant de manœuvrer les distributeurs ; les fils
sont marron au + 24 V, bleus au 0 V, gris hors tension, et un
court-circuit coupe tout. Un clic sur un bouton le tient appuyé, un clic
sur un interrupteur le bascule.

Le **relais temporisé** (KT) se règle en secondes, dans un sens ou dans
l'autre : *au travail*, ses contacts basculent quand la bobine est restée
alimentée toute la durée, et reviennent aussitôt à la coupure ; *au repos*,
ils basculent aussitôt et reviennent quand la bobine est restée hors tension
toute la durée. Une interruption avant la fin remet la durée à zéro. Un
contact est temporisé dès qu'il désigne un relais KT. La durée suit le temps
simulé (pause, pas à pas, vitesse), le temps restant s'affiche à côté de la
bobine et dans ses propriétés, et l'arrêt de la simulation remet tout à zéro.
Notre modèle, sans se réclamer d'une norme ni d'un fabricant : un relais KT
réagit après les relais ordinaires (K), une fois ceux-ci stables. Une bobine
KT qui passe d'un relais K à un autre au même instant n'est donc pas coupée,
et une impulsion fugitive ne la commande pas. Attention à la course : si K1 et
KT1 sont commandés par le même bouton, K1 agit le premier, et un relais
commandé par K1 en série avec un contact que KT1 va ouvrir a le temps de
s'enclencher et de se maintenir. Un relais K qui bat sans fin ne termine
aucune durée.
Symboles CEI 60617 redessinés d'après trois documents publics concordants
([liste de symboles Maxem](https://support.maxem.io/hubfs/IEC%2060617%20SYMBOLS.pdf),
[aide AutoCAD Electrical](https://help.autodesk.com/cloudhelp/2019/FRA/AutoCAD-Electrical/files/GUID-DA927086-EEAF-48CB-B9B1-634A4B48C8C7.htm),
[cours de temporisation](http://michel.all.free.fr/Fichierstexte/tempo.pdf)) ;
la norme elle-même n'a pas été consultée.

Exemples, ouverts dans leur espace : électropneumatique 1 à 4 (commande directe, commande indirecte
par relais, marche-arrêt par auto-maintien, aller-retour par fin de
course) et électrohydraulique 1 à 5 (4/3 à deux bobines, pressostat et
voyant ; va-et-vient continu par fins de course ; presse à retour au
pressostat ; pompe à vide au repos et relais verrouillés ; serrage maintenu 3 s par un
relais temporisé, puis retour), vérifiés par `cargo test -j 4 -p hydropneu-core elec_tests`.

Convertir un montage Hydro+Pneu en image, sans l'interface :

```sh
cargo run -j 4 -p hydropneu-format --example hplus2svg -- montage.h+p schema.svg
```

Simuler un montage sans l'interface (positions et vitesses des tiges,
pression maximale ; distributeurs sur la case de gauche) :

```sh
cargo run -j 4 --release -p hydropneu-format --example simulate -- montage.h+p 30
```

## Organisation

| Crate | Rôle |
|---|---|
| `hydropneu-core` | modèle de circuit, catalogue, calculs de référence, futur solveur (aucune dépendance d'interface) |
| `hydropneu-symbols` | symboles ISO 1219 en primitives vectorielles, tracé des conduites, export SVG |
| `hydropneu-format` | fichiers `.hpn` (JSON) et import des montages Hydro+Pneu `.h+p` |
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
