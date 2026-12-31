# Cadrage — simulateur hydraulique et pneumatique

Version 0.2 — 16/12/2026. Document de travail.

Références (dossier `Source/`, non suivi par git) :

- `TP analyse de cablage hydraulique v4.01.pdf` : TP1 BUT GMP S4, 14 pages ;
- `Circuits/` : les 2 circuits fournis aux étudiants pendant le TP ;
- `Montages/` : 9 montages Hydro+Pneu (circuit de base, vérins en parallèle
  équilibrés / déséquilibrés / séquencement strict, réglage de vitesse par
  limiteur de débit avec ou sans charge, charge motrice, régulateur de débit).
- `Correction/` : 8 montages corrigés de la version « pince » du TP (pince
  seule, instrumentée, avec charge ; limiteur de débit à l'admission et au
  refoulement ; régulateur de débit à l'admission, au refoulement, charge
  motrice) et 5 captures d'écran (approche rapide par distributeur 2/2 en
  dérivation du limiteur ou du régulateur, distributeur 4/3 à centre ouvert
  P→T).

Décisions prises le 16/12/2026 :

- interface moderne dans le style de SolidCraft (§4), pas la copie de l'original ;
- dépôt séparé, **directement intégrable dans ELEXIA** (§5.3) ;
- ELEXIA n'est pas réservé au GEII : le module servira à d'autres départements
  (GMP d'abord).

---

## 1. Ce que fait le TP aujourd'hui (besoin minimal)

Le TP1 utilise Hydro+Pneu pour trois montages :

| Montage | Ce que l'étudiant fait | Ce que le logiciel doit savoir faire |
|---|---|---|
| 1. Vérin double effet | Pose et paramètre 7 composants, câble avec des T, lance la simulation, actionne le distributeur à la souris, relève p et Q en 4 points (centre, sortie, rentrée de tige), puis ouvre un circuit instrumenté et ajoute une masse de 5000 kg | Éditeur de schéma, dialogues de paramètres, simulation temps réel avec pause / pas à pas, commande manuelle du distributeur, manomètres et débitmètres, charge mécanique sur la tige |
| 2. Régulation de vitesse | Ouvre un circuit fourni, règle un limiteur de débit (1 mm², 0,5 mm²), change la masse (2000, 5000, 6000 kg), puis remplace par un régulateur à balance de pression | Ouverture de fichiers de circuit, réglage en cours de simulation, limiteur non compensé vs régulateur compensé (le cœur pédagogique : la vitesse dépend de la charge ou non) |
| 3. Vérins en parallèle, séquencement | Pas détaillé dans le PDF ; montages fournis : `2-1 Vérins en ll`, `2-2 … désequilibrés`, `2-3 … séquencement strict` | Deux vérins sur une même alimentation (le moins chargé part le premier), puis séquence imposée (clapets de séquence / distributeurs pilotés, fins de course) |

Composants et paramètres cités par le sujet :

- **Pompe à cylindrée fixe** : 5 cm³/tr, engrenages, ηv 92 % (neuve), ηm 97 %.
- **Moteur électrique** : 3 kW, 50 Hz, 1500 tr/min (accouplé à la pompe).
- **Vérin double effet** : Ø piston 100 mm, Ø tige 40 mm, course 500 mm,
  joints à lèvres, fuites internes faibles ; masse en bout de tige.
- **Distributeur 4/3 centre fermé**, à commande manuelle (clic sur la case).
- **Limiteur de pression à action directe** : ouverture 100 bar.
- **Filtre** : 20 µm, 50 L/min nominal, colmatage 50 %.
- **Réservoir**, **raccords en T**.
- **Limiteur de débit** (section réglable en mm²), **régulateur de débit** à balance.
- **Instruments** : manomètres (M1…M6), débitmètres (D1…D4), et d'après la
  barre d'outils, tachymètre, wattmètre, thermomètre.

Cas de validation tirés du TP (calcul à la main) :

- Débit pompe : 5 cm³/tr × 1500 tr/min × 0,92 = **6,9 L/min**.
- Section piston 78,5 cm², section annulaire 66,0 cm².
- Vitesse de sortie à vide ≈ 6,9 / 60 / 78,5 = **1,46 cm/s** (course en ≈ 34 s) ;
  rentrée ≈ 1,74 cm/s.
- Centre fermé : tout le débit passe au limiteur, p1 ≈ 100 bar (+ surpression
  de la caractéristique), Q vérin = 0.
- Masse 5000 kg verticale : p ≈ 49 kN / 78,5 cm² ≈ **62,5 bar** côté fond.
- Puissance hydraulique au tarage : 100 bar × 7,5 L/min ≈ 1,25 kW (< 3 kW moteur).

Ces valeurs deviennent des tests automatiques du moteur (section 3.5).

---

## 2. Fonctionnalités

### 2.1 Version 1 (couvre le TP1 en entier)

**Édition de schéma**
- Palette de composants par familles (sources, distribution, régulation,
  actionneurs, conditionnement, mesure), symboles normalisés **ISO 1219-1**.
- Glisser-déposer sur grille, rotation (Ctrl-R) et miroir, déplacement,
  suppression, copier / coller, annuler / rétablir.
- Câblage orifice à orifice avec routage orthogonal ; raccords en T explicites
  (comme dans le logiciel d'origine) et jonction automatique en option.
- Liaisons mécaniques distinctes des conduites (arbre moteur–pompe, masse–tige).
- Paramètres dans le panneau de propriétés (double-clic ⇒ focus), avec unités
  affichées et bornes (pas de boîtes de dialogue modales, voir §4).
- Vérification du schéma avant simulation : orifice libre, conduite en l'air,
  pompe non entraînée, circuit sans réservoir, court-circuit pompe–réservoir.

**Simulation**
- Démarrer / pause / pas à pas / arrêt / réinitialiser ; vitesse de lecture
  (× 0,1 à × 10) pour les mouvements lents.
- Commande des distributeurs à la souris (clic sur la case), y compris pendant
  la simulation ; boutons poussoirs, leviers à crans.
- Réglage des paramètres en cours de simulation (section du limiteur, masse,
  tarage).
- Animation : remplissage des chambres du vérin, déplacement de la tige,
  couleur des conduites selon la pression (dégradé) et flèches de sens du débit.
- Lecture directe : survol d'une conduite ⇒ p et Q ; instruments posés sur le
  schéma (manomètre, débitmètre, tachymètre, wattmètre).
- Courbes temporelles (p, Q, position, vitesse, puissance) des grandeurs
  choisies, avec curseurs et export CSV.

**Fichiers**
- Format ouvert JSON versionné (`.hpn`), lisible et comparable sous git.
- Bibliothèque de circuits d'exemple : montages 1, 2 (limiteur et régulateur), 3.
- Export image (PNG / SVG) du schéma pour les comptes rendus.

### 2.2 Version 2

- **Pneumatique** : compresseur / source de pression, FRL, distributeurs 3/2 et
  5/2, vérins simple et double effet, limiteurs de débit unidirectionnels,
  silencieux, capteurs de fin de course, cellules OU / ET.
- **Séquencement** : capteurs de position, distributeurs pilotés, clapets de
  séquence, temporisations ; commande par GRAFCET simple (ou lien avec le
  module GRAFCET d'ELEXIA, voir §5).
- Commande électrique : bobines de distributeurs, boutons, relais (électro-
  hydraulique / électropneumatique).
- Accumulateur, clapet piloté, réducteur de pression, moteur hydraulique, vérin
  rotatif, diviseur de débit.
- Mode « TP guidé » : fiche d'étapes à côté du schéma, questions avec réponse
  numérique vérifiée, relevé exportable.
- Pannes injectables par l'enseignant (colmatage, fuite interne, ressort cassé).

### 2.3 Hors périmètre (pour l'instant)

- Thermique (échauffement de l'huile), cavitation, coups de bélier détaillés.
- Dimensionnement catalogue (références constructeurs).
- Export vers le format `.h+p` (seul l'import est prévu, §2.4).

### 2.4 Import des fichiers Hydro+Pneu (`.h+p`)

**Fait (16/12/2026)** : les 19 fichiers du TP (11 montages, 8 corrigés)
s'ouvrent sans perte de conduite ni orifice libre
(`hydropneu-format/src/hplus.rs`, test `course_files_import_cleanly`).

Le format est **du texte** (Latin-1, fins de ligne CRLF), une valeur par ligne :

```text
Hydro+Pneu_v1.1_Copyright_1997_2002
(4 lignes vides)
N                                    nombre de composants
type, 0, (x,y), valeurs…             N enregistrements ; longueur fixée par le type
L                                    nombre de conduites
n, n × (x,y), typeA, numA, orificeA, typeB, numB, orificeB
0, 0
```

- Positions en pixels (import : 4 px par pas de grille).
- Les deux dernières valeurs d'un enregistrement : angle (degrés, sens
  trigonométrique) et retournement gauche-droite (appliqué après la rotation).
- Valeur 0 : numéro du composant (repère `P1`, `VDE2`…), propre à son type ;
  pour le distributeur, c'est la valeur 3.
- Moteur et pompe sont liés par juxtaposition, la masse par sa position sur la
  tige du vérin (pas par son numéro : dans les « pince », la masse 1 charge le
  vérin 2). L'import reconstruit ces liaisons.

| Code | Composant | Valeurs utiles | Orifices (0, 1, …) |
|---|---|---|---|
| 0 | vérin double effet | 2 : Ø piston (cm) ; 4 : Ø tige (cm) ; 5 : course (cm) | fond, tige |
| 3 | pompe à cylindrée fixe | 1 : cm³/tr ; 4 : ηv % ; 5 : ηm % | refoulement, aspiration |
| 11 | moteur électrique | 7 : kW ; 8 : tr/min | (arbre) |
| 12 | moteur thermique | 7 : kW ; 8 : tr/min | (arbre) |
| 13 | limiteur de pression | 1 : tarage (bar) | entrée, sortie |
| 16 | clapet de séquence | 3 : pression d'ouverture (bar) | sortie, entrée |
| 21 | réservoir | — | orifice |
| 23 | masse | 1 : kg | — |
| 57 | charge motrice | 1 : kg | — |
| 34, 35 | manomètre, débitmètre | posé sur la conduite la plus proche (§7, étape 5) | — |
| 40 | distributeur | 0 : voies ; 1 : positions ; 2 : centre (7 fermé, 10 P→T) ; 4/3 ou 2/2 | 4/3 : P, A, B, T ; 2/2 : P, A |
| 41 | raccord en T | — | 3 voies |
| 46 | limiteur de débit unidirectionnel | 1 : section (mm²) | entrée (passage étranglé), sortie |
| 56 | régulateur de débit | 1 : section (mm²) | entrée, sortie |
| 58 | filtre | 1 : L/min ; 2 : colmatage % ; 3 : µm | sortie, entrée |

Valeurs encore inconnues (sans effet sur l'import) : pompe valeur 2 (20 ou
14,4), limiteur de pression valeur 4 (10), masse valeur 6 (course du vérin).
Un fichier importé s'enregistre au format `.hpn`. Le schéma est recalé sur la
grille ; nos symboles n'ayant pas la taille des originaux, il reste parfois un
décrochement d'un pas sous un distributeur. (Lire un format de fichier pour
l'interopérabilité ne pose pas de problème ; on ne reprend rien du code ni des
dessins du logiciel d'origine.)

---|---|---|
| 0 | vérin double effet | 78,540 cm² ; 10 cm ; 65,973 cm² ; 4 cm ; 50 cm |
| 3 | pompe à cylindrée fixe | 5 cm³/tr ; 20 ; 92 % ; 97 % |
| 11 | moteur électrique | 3 kW ; 1500 tr/min |
| 13 | limiteur de pression | 100 bar ; 10 (surpression ?) |
| 21 | réservoir | — |
| 34, 35 | coudes / segments de conduite (à confirmer) | angle 90°, 180°, 270° |
| 40 | distributeur 4/3 | — |
| 41 | raccord en T | orientation |
| 58 | filtre | 50 ; 50 L/min ; 20 µm |

Les 19 fichiers (11 montages + 8 corrigés) forment un bon corpus pour finir le décodage (limiteur et
régulateur de débit, masse, instruments, liaisons). **Objectif version 1 :
ouvrir les 19 montages existants** et les convertir au format `.hpn`, ce qui
sert aussi de jeu d'essai du moteur. (Lire un format de fichier pour
l'interopérabilité ne pose pas de problème ; on ne reprend rien du code ni des
dessins du logiciel d'origine.)

---

## 3. Moteur de calcul

### 3.1 Principe : réseau à paramètres localisés

Comme le moteur SPICE d'ELEN (MNA + Newton-Raphson), le circuit est un graphe :

- **Nœuds** (une conduite et ses raccords = un nœud) : inconnue = **pression**
  p. Chaque nœud porte une capacité hydraulique C = V / β (volume de la
  conduite, β ≈ 1,4·10⁹ Pa pour l'huile, éventuellement réduit pour l'air
  dissous), d'où dp/dt = (ΣQ_entrants) / C.
- **Branches** (orifices des composants) : débit Q = f(Δp, état), lois non
  linéaires.
- **États mécaniques** : position x et vitesse v des tiges, vitesse angulaire
  ω des arbres ; m·dv/dt = p_A·A_A − p_B·A_B − F_frottement − F_charge.
- **Événements** : butées de fin de course, ouverture des clapets, changement
  de position des distributeurs.

C'est un système différentiel raide (C très faible ⇒ constantes de temps de
l'ordre de la milliseconde, alors que le vérin bouge en dizaines de secondes).

### 3.2 Intégration

- **Euler implicite** (puis BDF2) avec **Newton-Raphson** à chaque pas sur
  toutes les inconnues (pressions, vitesses) ; jacobien creux assemblé par
  « stamps », comme en MNA.
- Pas adaptatif (contrôle de l'erreur, réduction aux événements), pas maximal
  lié à l'affichage (≈ 10 ms) pour l'animation temps réel.
- Butées et clapets : contraintes complémentaires traitées par régularisation
  (raideur de butée, loi d'ouverture continue) pour garder Newton convergent ;
  détection d'événement et redémarrage si besoin.
- Aucune dépendance à l'interface : le moteur s'appelle `step(dt)` et expose un
  état lisible (pressions, débits, positions), testable en ligne de commande.

### 3.3 Lois des composants (version 1)

| Composant | Loi |
|---|---|
| Orifice (distributeur, limiteur de débit) | Q = Cd·A·√(2|Δp|/ρ)·sign(Δp), régularisé en laminaire sous un Δp de transition (dérivée finie en 0) |
| Distributeur 4/3 | 4 orifices dont la section dépend de la position (tableau par case), recouvrement, ouverture progressive sur un temps de manœuvre |
| Pompe cylindrée fixe | Q = Cyl·N − k_fuite·p (k réglé pour ηv au point nominal), couple = Cyl·p / (2π·ηm) |
| Moteur électrique | caractéristique couple–vitesse asynchrone simplifiée (glissement), puissance nominale ; option vitesse imposée |
| Limiteur de pression direct | section d'ouverture ∝ (p − p_tarage) au-delà du tarage (gradient de surpression), clapet du 1er ordre |
| Régulateur de débit à balance | orifice réglable + balance maintenant Δp constant (≈ 5 à 10 bar) aux bornes de l'orifice ⇒ Q indépendant de la charge |
| Clapet anti-retour | orifice à section fonction de Δp − p_ouverture, régularisé |
| Filtre | Δp = R(colmatage)·Q (+ terme quadratique), colmatage multiplie R |
| Vérin double effet | 2 chambres de volume V0 + A·x (capacité variable), fuite interne k·(pA − pB), frottement de Coulomb + visqueux dépendant du type de joints, butées |
| Masse / charge | masse ajoutée à l'équipage mobile, poids selon l'orientation du vérin, effort extérieur |
| Réservoir | nœud à pression atmosphérique (référence) |
| Conduite | volume (capacité) ; perte de charge en option (version 2) |

Unités internes SI (Pa, m³/s, m, s) ; affichage en bar, L/min, cm³/tr, mm, mm².

### 3.4 Pneumatique (version 2)

Proposition du 17/12/2026, à valider : pas encore de sujet de TP
pneumatique (§6.2), on part des montages classiques d'initiation.

**Contenu du premier lot.**

| Famille | Composants |
|---|---|
| Sources | source d'air comprimé (réseau à pression réglable, 6 bar par défaut), unité de conditionnement FRL (filtre, régulateur de pression à décharge, lubrificateur sans effet sur le calcul) |
| Distribution | distributeurs 3/2 (NF ou NO) et 5/2, commandes : bouton-poussoir, levier, pédale, galet, pilotage pneumatique (orifices 12 et 14), ressort ; 5/2 bistable à double pilotage (mémoire) |
| Capteurs | distributeur 3/2 à galet actionné par la tige d'un vérin (capteur de fin de course a0, a1…), réglé par le vérin et la position (rentrée, sortie, ou une cote) |
| Logique | cellule OU (sélecteur de circuit), cellule ET (deux pressions) |
| Débit | limiteur de débit unidirectionnel (réglage d'échappement), étrangleur |
| Actionneurs | vérin simple effet à rappel par ressort, vérin double effet (amorti ou non) |
| Échappement et mesure | silencieux, manomètre, débitmètre (L/min normaux) |

Montages d'exemple visés : commande directe et indirecte d'un vérin simple
effet, réglage de vitesse à l'échappement, commande par cellule ET
(bimanuelle) et OU (deux postes), aller-retour semi-automatique A+ A−
par capteurs de fin de course, cycle continu, puis séquence à deux vérins
A+ B+ A− B−. Temporisation pneumatique et séquenceur dans un lot suivant.

**Modèle.** Même moteur (Euler implicite + Newton) ; le domaine est porté
par l'orifice (`PortDomain::Pneumatic`), donc par le nœud : un nœud
pneumatique conserve la **masse** d'air, un nœud hydraulique le volume
d'huile. Les deux ne se relient pas (refus à la pose de la conduite).

- Nœud : pression absolue p, masse m = p·V / (r·T) à température constante
  T = 293 K (isotherme), V = volume de conduite (réglable, 5 cm³ par défaut)
  + volume des chambres de vérin reliées (V₀ + A·x, variable). L'atmosphère
  (silencieux, orifices 3 et 5, rappel du simple effet) est un nœud fixé à
  1,013 bar.
- Orifices selon **ISO 6358** : ṁ = C·ρ₀·p₁·ψ(p₂/p₁), avec ψ = 1 en
  écoulement sonique (p₂/p₁ ≤ b) et ψ = √(1 − ((p₂/p₁ − b)/(1 − b))²) en
  subsonique ; régularisé (linéaire) près de p₂ = p₁ pour garder Newton
  convergent. Conductance sonique C en L/(s·bar) et rapport critique b
  réglés par composant : distributeur ≈ 2 L/(s·bar) et b = 0,3
  (≈ 500 L/min normaux sous 6 bar), limiteur de débit réglable de 0 à
  1 L/(s·bar), silencieux ≈ 3 L/(s·bar).
- Vérin : effort (p₁·A₁ − p₂·A₂ − p_atm·A_tige), masse, frottements sec et
  visqueux, butées raidies ; mêmes états x, v qu'en hydraulique.
- Pilotage : un distributeur piloté bascule quand la pression de pilotage
  dépasse un seuil (2 bar relatifs par défaut) ; seuil lissé, et
  basculement franc comme en hydraulique.
- Galet : le moteur relit la position de la tige du vérin désigné à chaque
  pas et commande le distributeur (course d'actionnement 2 mm avant la
  butée).
- Affichage : couleurs de pression sur 0–8 bar, débit en L/min normaux
  (ANR, 1,013 bar, 20 °C).

Limites assumées : température constante (pas de refroidissement à la
détente), pas de fuites, pas de pertes dans la longueur des tubes.

**Validation** (tests du moteur, calcul à la main à ±2 %) : remplissage
d'un réservoir par un orifice sonique (pente dp/dt = C·ρ₀·p₁·r·T/V),
débit d'un distributeur sous 6 → 5 bar (débit nominal), vitesse d'un vérin
réglée à l'échappement (débit massique du limiteur / masse volumique de
la chambre côté tige), effort d'un vérin à l'arrêt (p·A), séquence A+ A−
qui s'enchaîne sans rester bloquée.

### 3.5 Validation

- Tests unitaires par composant (loi statique, signe, dérivées).
- Tests de circuit contre les valeurs calculées du §1 (débit pompe, vitesses,
  pression sous charge, débit au limiteur en centre fermé), à ±2 %.
- Comparaison qualitative avec Hydro+Pneu sur les montages 1 et 2 (relevés à
  faire sur le logiciel d'origine : à prévoir).

### 3.6 Couplage avec ELEN et ENER (montages mixtes)

Besoin (16/12/2026) : un même montage peut mêler **électricité / électronique
(ELEN), électrotechnique (ENER), hydraulique et pneumatique (HYDROPNEU)**,
chaque technologie calculée **par son propre moteur**. Exemples : moteur
asynchrone d'ENER qui entraîne la pompe ; bobine d'électrovanne commandée par
un circuit ELEN ou un contacteur ENER ; pressostat et fins de course qui
ferment des contacts ; capteur de pression 4-20 mA lu par un montage ELEN.

**État d'ELEXIA (exploration du 16/12/2026)**

| Moteur | Pas à pas ? | Points d'accroche |
|---|---|---|
| ENPU (`enpu-sim`) | oui : `SimulationEngine::step`, `set_param`, `set_control`, `quantity` | `ideal_switch` commandé par `Signal` ; MAS : `set_param("load_constant")`, lecture `speed` / `torque` |
| ENER (`ener-core`) | oui : `TransientSession` (`advance`, `set_control`, `speed`, `torque`), sur ENPU ; et un régime établi par point fixe (`lab::evaluate`) | déjà de la co-simulation interne : arbre MCC intégré hors du moteur avec un pas de retard (`update_dc_shafts`), barrière et fins de course pilotant la logique (`Controller::advance`) ; charges mécaniques en liste fermée (pas de charge « externe ») |
| ELEN (`elen-spice`) | **non** : transitoire calculé d'un bloc, ou point de fonctionnement quasi statique | le pont PIC fait déjà une relaxation à chaque image (tensions lues → PIC → sources de Thévenin) ; pas de relais, bobine ni source réglable de l'extérieur |
| GRAFCET | oui, pas fixe | trait `Plant` (capteurs, actionneurs, `update(dt)`) et `couple(engine, plant, dt)` : le bon modèle d'interface E/S nommée |

Le lanceur n'exécute qu'un module à la fois et ne partage aucun état ; GEII-3D
interdit pour l'instant le couplage entre moteurs (« règle 2 » de
`docs/vr/MOTEURS_PHYSIQUES.md`).

**Conception retenue : co-simulation maître-esclaves à macro-pas**

- Une petite crate neutre, **`elexia-cosim`**, développée ici et destinée à
  rejoindre `crates/common/` d'ELEXIA. Elle définit :
  - les **ports de couplage** typés par domaine, avec leur paire effort / flux
    et leur unité : mécanique en rotation (couple ↔ vitesse), mécanique en
    translation (force ↔ vitesse), électrique (tension ↔ courant), hydraulique
    et pneumatique (pression ↔ débit), signal logique ou analogique ;
  - le trait **`CoSimEngine`** que chaque moteur implémente par un adaptateur :
    liste des ports, `set_input`, `output`, `advance_to(t)` qui peut s'arrêter
    plus tôt sur un **événement** (fin de course, pressostat, clapet), et une
    indication du prochain instant d'événement connu ;
  - l'**orchestrateur** : macro-pas (≈ 1 à 10 ms), échange des variables de
    couplage à chaque macro-pas avec un pas de retard (comme `update_dc_shafts`
    d'ENER), coupure du macro-pas au premier événement (comme
    `Controller::advance` d'ENER).
- Les échelles de temps s'y prêtent : électrique µs–ms, hydraulique ms–s,
  logique en événements.
- **HYDROPNEU** implémente `CoSimEngine` dès le départ, et garde des modèles
  électriques simplifiés internes (moteur à caractéristique, bobine idéale,
  contact) pour fonctionner seul.
- **Adaptateurs côté ELEXIA** (à écrire dans ELEXIA, pas ici) :
  - ENER / ENPU : `TransientSession` ; le couple de la pompe est injecté dans
    la MAS par `set_param("load_constant")`, la vitesse relue ; les bobines et
    contacts passent par `ideal_switch` + `Signal`. Il manque une variante de
    charge externe (`MechLoad::External`, `AcLoad::External`) et un
    `set_param` sur la charge de la MCC ;
  - ELEN : d'abord en **quasi-statique** (comme le pont PIC : point de
    fonctionnement recalculé quand une grandeur de couplage change), ce qui
    suffit pour bobines, capteurs et fins de course ; plus tard une vraie
    session pas à pas dans `elen-spice` (relais, source réglable, bobine R-L).

**Montages mixtes dans les éditeurs**

- Les composants de frontière ont deux faces : *moteur électrique* (ENER) ↔
  *arbre* (HYDROPNEU), *électrovanne* (bobine électrique ↔ distributeur),
  *pressostat / fin de course* (grandeur fluide ou position ↔ contact),
  *capteur de pression* (pression ↔ signal 4-20 mA / 0-10 V).
- Un document mixte = un sous-circuit par technologie + une table de liaisons
  entre ports de couplage. Chaque éditeur (ELEN, ENER, HYDROPNEU) affiche les
  composants de frontière des autres technologies et délègue leur calcul au
  moteur concerné.
- Le format `.hpn` réserve dès la version 1 une section `couplages` (vide tant
  que le module est seul).

**Décisions à prendre côté ELEXIA** (hors de ce dépôt) : ajouter la session
pas à pas d'ELEN ; ajouter les charges externes d'ENER ; lever ou adapter la
règle 2 de GEII-3D si les montages mixtes doivent y vivre ; donner au lanceur
un hôte de co-simulation (plusieurs moteurs actifs à la fois).

---

## 4. Interface

L'interface d'Hydro+Pneu date des années 2000 (barres d'icônes minuscules,
fenêtres grises, symboles pixelisés). On ne la reproduit pas : le modèle est
**SolidCraft** (CAO paramétrique, Rust + egui), que les étudiants de GMP
peuvent d'ailleurs croiser.

### 4.1 Disposition (reprise de SolidCraft)

```
┌──────────────────────────────────────────────────────────────────────────┐
│ ● ● ●  ≡  ⌂  Fichier  💾 ↶ ↷ │ Montage 1 + × │ Montage 2 × │ +    ⚙ ? v0.1 │  barre de titre et onglets de documents
├──────────┬───────────────────────────────────────────────────────────────┤
│ Hydrau-  │ Schéma  Simulation  Mesures  Insérer  Vue   🔍 Rechercher…   │  onglets du ruban
│ lique ▾  │ [pompe][moteur] │ [4/3][4/2][3/2] │ [limiteur][régul.] │ … │  ruban : grosses icônes + libellés,
│ Espace   │   Sources ▾     │  Distribution ▾ │   Régulation ▾     │   │  groupes déroulants
├──────────┴───────────┬───────────────────────────────────────────────────┤
│ Navigateur      🔍 … │                                                   │
│ ▾ Montage 1          │        zone de schéma : grille fine, zoom,        │
│   ▾ Réglages         │        symboles ISO 1219 vectoriels, conduites    │
│     Fluide : HLP 46  │        colorées par la pression                   │
│     Unités : bar,L/min│                                                  │
│   ▾ Composants (18)  │                                  ┌───────────┐    │
│     P1 pompe 5 cm³/tr│                                  │ ▶ ❚❚ ⏭ ■ │    │  commandes de simulation
│     VDE1 vérin Ø100  │                                  │ t = 12,4 s│    │  flottantes
│   ▾ Mesures          │                                  └───────────┘    │
│     M1 manomètre     │                                                   │
│   ▸ Courbes          ├───────────────────────────────────────────────────┤
│ Propriétés (sélection)│  courbes p(t), Q(t), x(t) — repliable            │
└──────────────────────┴───────────────────────────────────────────────────┘
```

- **Onglets de documents** en haut, plusieurs circuits ouverts à la fois.
- **Ruban** à onglets (Schéma, Simulation, Mesures, Insérer, Vue), grosses
  icônes avec libellé, regroupées (Sources, Distribution, Régulation,
  Actionneurs, Conditionnement, Mesure) avec menu déroulant par groupe.
- **Espace de travail** à gauche (Hydraulique, Pneumatique,
  Électrohydraulique, Électropneumatique), qui change le contenu du ruban, comme « Conception »
  dans SolidCraft.
- **Recherche de commandes** (raccourci `S` ou Ctrl-K) : taper « régulateur »
  pose le composant.
- **Navigateur** en arbre : réglages du document (fluide, unités, précision),
  composants avec leurs paramètres principaux, instruments, courbes, vues
  nommées. Clic dans l'arbre ⇒ sélection sur le schéma et inversement.
- **Panneau de propriétés** sous le navigateur (ou flottant) à la place des
  boîtes de dialogue modales : modification directe, unités, curseurs pour les
  réglages (section du limiteur, masse, tarage), y compris en simulation.
- **Commandes de simulation flottantes** dans la zone de schéma, avec le temps
  simulé et la vitesse de lecture.

### 4.2 Rendu du schéma

- Symboles ISO 1219 dessinés en vectoriel par le code (nets à tout zoom),
  traits fins, couleur d'accent sur la sélection, orifices visibles (P, T, A,
  B) au survol pendant le câblage.
- Conduites arrondies aux coudes, **couleur selon la pression** (palette
  continue, légende repliable), animation du sens d'écoulement (tirets qui
  défilent), conduites de retour et de pilotage distinguées (trait plein,
  tireté).
- Vérins animés : remplissage des chambres coloré par la pression, tige et
  masse qui se déplacent, cote de position affichée.
- Distributeurs : la case active est mise en évidence, clic sur une case pour
  la sélectionner, survol ⇒ aperçu des passages.
- Bulles de mesure au survol d'une conduite (p, Q), instruments posés comme
  des cadrans modernes (valeur numérique + aiguille).

### 4.3 Thèmes, polices, accessibilité

- Thème **sombre** par défaut comme SolidCraft, thème **clair** pour la
  projection en salle et l'impression ; taille de l'interface réglable.
- Police IBM Plex Sans / Plex Mono (licence OFL, utilisable librement).
- Couleurs de pression choisies lisibles par les daltoniens (palette
  séquentielle type « viridis » ou rouge–bleu contrôlée).
- Tout au clavier (raccourcis affichés dans les infobulles), interface en
  français.

### 4.4 Ce qu'on reprend de SolidCraft, et ce qu'on ne reprend pas

SolidCraft est sous MIT OR Apache-2.0 **sauf** ses icônes d'interface, son nom
et son logo (licence « Brand », `LICENSE-BRAND` : autorisation écrite
nécessaire pour les utiliser dans un autre programme). Donc :

- **on reprend librement** l'organisation de l'écran, les idées d'ergonomie,
  les jetons de thème (couleurs, espacements, rayons des fichiers
  `crates/look/themes/*.json`) et la police IBM Plex ;
- **on dessine nos propres icônes** (de toute façon les icônes de composants
  sont les symboles ISO 1219, dessinés par le code) ;
- **on ne dépend pas des crates SolidCraft** : SolidCraft est en egui 0.37
  avec un eframe modifié, ELEXIA en egui 0.33. Une petite couche de style à nous
  (`hydropneu-ui`, voir §5.2) reproduit le look sur la version d'egui d'ELEXIA.

## 5. Stack technique et place dans ELEXIA

### 5.1 Options étudiées

| | A. Rust + egui (stack d'ELEXIA) | B. TypeScript + React + SVG, Tauri pour le bureau | C. Python (Qt) |
|---|---|---|---|
| Web | WASM (trunk), éprouvé dans ELEXIA (35 modules en ligne) | natif | non (ou Pyodide, lourd) |
| macOS / Linux / Windows | binaire natif unique | Tauri (WebView) | PyInstaller, lourd |
| Moteur de calcul | Rust, rapide, testé (`cargo test`) | TS (ou Rust→WASM : deux langages) | numpy/scipy, rapide à écrire |
| Éditeur de schéma | à écrire en egui (déjà fait pour ELEN, AUTO, GRAFCET) | le plus confortable (SVG, DOM) | QGraphicsScene, confortable |
| Réutilisation | `common-*` d'ELEXIA : courbes, oscilloscope, aide, fichiers, menus, TP guidés, rapports | stack front habituelle (React 19, Zustand…) | aucune |
| Déploiement | `elexia.univ-lyon1.fr` (CAS Lyon 1 déjà en place) | à monter | — |

### 5.2 Proposition

**Option A : Rust + egui/eframe, moteur en crate Rust pure.** C'est la seule
option qui donne web + trois OS d'un seul code sans WebView ni second langage,
et c'est celle d'ELEXIA : mêmes outils, mêmes habitudes, intégration possible
sans réécriture.

Organisation prévue (workspace Cargo) :

```
crates/
  hydropneu-core/     moteur : graphe, composants, solveur, sans dépendance UI
  hydropneu-format/   lecture / écriture des circuits (.hpn, JSON, serde) et import .h+p
  hydropneu-symbols/  dessin des symboles ISO 1219 (primitives indépendantes du rendu)
  hydropneu-ui/       style « SolidCraft » sur egui : thème, ruban, navigateur, panneaux
  hydropneu-app/      application eframe (bureau + web), et point d'entrée pour ELEXIA
  elexia-cosim/   ports de couplage, trait CoSimEngine, orchestrateur (§3.6),
                  destiné à rejoindre crates/common/ d'ELEXIA
examples/         circuits du TP convertis (montage1.hpn, …)
```

### 5.3 Faut-il le mettre dans ELEXIA ?

**Pour** : le lanceur, le site web authentifié CAS, les composants communs
(courbes, aide, TP guidés, rapports), la CI et le packaging (macOS, Linux,
Windows, iOS) existent déjà ; ELEXIA a déjà un module AUTO (régulation) et
GRAFCET avec qui le séquencement pneumatique dialoguerait bien ; même moteur
« réseau à nœuds » que ELEN/ENPU.

**Contre** : le workspace fait 147 crates, donc des compilations longues sur cette
machine (16 Go) au début d'un projet où l'on itère beaucoup ; le cycle de
livraison d'ELEXIA (CI, versions, site) n'a pas à porter un prototype.

**Décision (16/12/2026)** : **dépôt séparé, directement intégrable dans
ELEXIA**, module `HYDROPNEU` ouvert à tous les départements (GMP d'abord).
Ce que « directement intégrable » impose dès le premier commit :

- **même version d'egui / eframe qu'ELEXIA** (0.33 aujourd'hui) et même édition
  Rust ; on suit les montées de version d'ELEXIA ;
- `hydropneu-core` sans aucune dépendance UI, appelable par `hydropneu-app`, par le
  lanceur ELEXIA ou par un moteur `hydropneu-vr` de GEII-3D (WASM) ;
- `hydropneu-app` expose l'interface du module comme les autres modules d'ELEXIA
  (à aligner sur le trait / la fonction d'entrée du lanceur
  `crates/unified-app`), et garde son propre `main` pour l'exécutable autonome ;
- le style SolidCraft vit dans `hydropneu-ui`, appliqué seulement à l'intérieur du
  module (il ne doit pas changer le thème du lanceur) ;
- contenus (cours, TP guidés, aide) au format de `common-content` /
  `common-tp` d'ELEXIA, pour être lus tels quels une fois intégrés ;
- côté ELEXIA : une famille « Mécanique et fluides » (ou « Fluides ») dans le
  lanceur, une *feature* `hydropneu` et un preset `gmp` ;
- l'intégration se fait par dépendance git (ou chemin) depuis le workspace
  ELEXIA ; on ne recopie pas les crates.

## 6. Questions ouvertes

1. **Relevés de référence** : le corrigé fourni (`Source/Correction/`) donne
   les montages attendus, pas les valeurs mesurées (p, Q, vitesses). Pour
   valider le moteur au-delà des calculs à la main, il faudra relever ces
   valeurs en faisant tourner Hydro+Pneu sur quelques montages corrigés
   (captures d'écran des instruments suffisent).
2. **Pneumatique** : un seul sujet (le TP1, hydraulique). Contenu proposé
   le 17/12/2026 au §3.4 (montages classiques d'initiation), à confirmer
   ou à remplacer par celui d'un sujet de TP.

Réglé le 16/12/2026 :

- **Distribution** : rien de plus que ce que fournit ELEXIA (site web, paquets
  du lanceur). Le module seul est un **exécutable portable sans installateur**
  (un binaire eframe : `.exe` sous Windows, `.app` zippée sous macOS, binaire
  ou AppImage sous Linux), plus la version web.
- **Nom** : **HYDROPNEU** (module ELEXIA), crates `hydropneu-*`, fichiers
  `.hpn`.

## 7. Prochaines étapes

1. **Fait (16/12/2026)** — Squelette du workspace Cargo (egui 0.33 comme ELEXIA) : `hydropneu-core`,
   `hydropneu-ui`, `hydropneu-app`, fenêtre au style SolidCraft (onglets, ruban,
   navigateur, zone de schéma vide), bureau + web ; fmt, clippy, tests.
2. **Fait (16/12/2026)** — Format `.h+p` décodé sur les 19 fichiers (§2.4) et
   importé ; composants des montages 2 et 3 au catalogue (moteur thermique,
   distributeur 2/2, centre P→T, clapet de séquence, limiteur et régulateur
   de débit, charge motrice) ; retournement des symboles ; ouvrir (.hpn, .h+p,
   glisser-déposer), enregistrer (.hpn), exporter le schéma en SVG.
3. **Fait (16/12/2026)** — Moteur `hydropneu-core::sim` : nœuds de pression
   (conduites + tés), Euler implicite + Newton amorti (jacobien par
   différences finies, LU dense), pas adaptatif ≤ 2 ms ; lois de tous les
   composants du catalogue (orifices régularisés, clapets à seuil, balance du
   régulateur, vérins à deux chambres variables + frottement + butées,
   cavitation, accumulateur polytropique, moteur hydraulique). Validé sur le
   §1 à ±2 % (6,9 L/min, 1,464 / 1,743 cm/s, 62,45 bar pour 5 t, débit au
   limiteur en centre fermé, butée), régulateur insensible à la charge,
   charge motrice retenue en échappement ; les 19 montages `.h+p` simulés.
   Interface : ▶ ⏸ ⏭ ⏹ (Espace), vitesse × 0,1 à × 10, conduites colorées
   selon la pression, tiges animées, mesures dans les propriétés.
   Grandeurs non portées par les composants (fluide, Cd, sections internes
   des clapets, volumes de conduite, frottements, pas maximal) : fenêtre
   « Paramètres du calcul » (onglet Simulation), enregistrées avec le montage
   (`settings` du `.hpn`, omis s'ils sont ceux par défaut) ; seules les
   constantes de lissage numérique restent dans `sim/laws.rs`.
4. **Fait (16/12/2026)** — Éditeur de schéma : tracé des conduites à la souris
   (orifice libre → orifice libre, ou piquage sur une conduite existante avec
   pose automatique d'un T), sélection et suppression d'une conduite (le T
   devenu inutile est retiré et les deux conduites refondues), orifices libres
   signalés, mesures sur la conduite sélectionnée. Montage 1 jouable.
5. **Fait (16/12/2026)** — Montages fournis vérifiés contre le calcul à la main
   (`crates/hydropneu-format/tests/tp_montages.rs`, ignoré sans `Source/`) :
   vérins en parallèle (débit partagé), déséquilibrés (le moins chargé
   d'abord), séquencement strict (clapet à 40 bar), limiteur en admission
   (vitesse qui baisse avec la charge), charge motrice à l'échappement
   (effet multiplicateur : ≈ 178 bar côté tige pour 100 bar au fond),
   régulateur (vitesse indépendante de 0 à 6000 kg). Outil
   `cargo run -p hydropneu-format --example simulate -- montage.h+p 30`.
   Appareils de mesure (16/12/2026) : manomètre (piqué par un T) et
   débitmètre (en ligne, 0,01 bar sous 10 L/min) au catalogue, valeur affichée
   en simulation ; bulle pression / débit au survol d'une conduite. Import
   `.h+p` : l'original rattache l'appareil à une conduite par un identifiant
   interne non reproductible (deux nombres qui changent d'un fichier à l'autre
   pour un même dessin) ; on prend la conduite hydraulique la plus proche de
   l'étiquette (≤ 15 pas), manomètre n et débitmètre n gardent leur numéro.
   Courbes (16/12/2026) : onglet Mesures. Chaque manomètre, débitmètre,
   vérin (position et vitesse de tige) et moteur hydraulique est relevé
   toutes les millisecondes de temps simulé, indépendamment de la cadence
   d'affichage (au-delà de 120 000 échantillons, un sur deux est retiré et la
   période doublée). D'abord 10 ms : trop grossier pour l'à-coup d'un vérin
   qui repart après un arrêt au centre (l'huile de la conduite pompe →
   distributeur, restée à la pression du limiteur, se détend dans le vérin :
   +50 % de vitesse sur une quinzaine de ms au montage 1, phénomène
   physique). Butées de fin de course raidies (1e9 N/m au lieu de 1e8 : le
   vérin Ø 100 du montage 1 y entrait de 0,66 mm sous 66 kN, avec une traîne
   de vitesse) ; tige en butée, la vitesse lue est nulle.
   Panneau sous le schéma, ouvert en entrant dans l'onglet : une bande par
   unité sur un axe du temps commun, une case par voie, durée affichée (tout,
   30 s, 10 s), curseur de lecture au survol qui donne toutes les valeurs au
   même instant. Les mesures restent après ⏹ jusqu'au départ suivant. Export
   CSV pour les comptes rendus : toutes les voies, « ; » et virgule décimale,
   BOM UTF-8 (tableur français). Le panneau est propre à HYDROPNEU : rien
   d'équivalent dans `common-*` (l'oscilloscope vise les signaux périodiques,
   le chronogramme les états logiques).
   Commandes des distributeurs (16/12/2026) : un bouton-poussoir ou une
   pédale face à un ressort n'agit que tant qu'on appuie (case prise à
   l'appui, ressort au relâchement, distributeur immobile sous le doigt) ;
   sans ressort, l'impulsion est gardée (bistable à deux boutons-poussoirs).
   Un levier garde toujours sa position (levier à crans) : c'est le défaut des
   distributeurs importés de Hydro+Pneu, qui restent manœuvrables d'un clic.
   On peut cliquer la case ou la commande dessinée à côté. Commande type au
   choix dans les propriétés (leviers, bouton-poussoir et rappel par ressort
   ou centrage par ressorts, bistable) ; les positions qui ne se tiennent
   qu'en appuyant y sont grisées.
   Outils des courbes (16/12/2026) : graphes réglables voie par voie (par
   défaut un par grandeur ; deux courbes dans un même graphe, ou une par
   graphe ; deux grandeurs au plus, la seconde en tirets sur un axe de
   droite), couleur de chaque voie (palette ou libre), zoom au rectangle
   (temps, et valeurs si le rectangle a de la hauteur), molette sur le temps,
   déplacement au clic droit glissé, zoom complet (double-clic) et zoom
   précédent. Curseurs A (clic) et B (clic droit), déplaçables : t, Δt,
   1/Δt, valeurs de chaque voie en A, en B et leur écart. Calculs sur une
   voie, entre A et B ou sur la vue : moyenne (trapèzes), minimum, maximum,
   pente A→B et pente des moindres carrés ; réponse à un échelon posé en A,
   valeur finale lue en B : temps de montée 10–90 %, temps de réponse à 5 %
   (dernière sortie de la bande ±5 % de l'écart), dépassement, avec repères
   sur la courbe. Panneau en plein écran (Échap pour revenir). Réglages
   gardés d'un essai à l'autre.
   Compte rendu PDF (16/12/2026) : Fichier, onglet Mesures ou panneau des
   courbes ; parties au choix. Schéma vectoriel (même dessin que l'export
   SVG), réglages de chaque composant (paramètres, commande, grandeurs
   calculées) et du calcul, valeurs mesurées (fin, minimum, maximum,
   moyenne), curseurs A et B, calculs sur la voie choisie, courbes en A4
   paysage telles qu'affichées (graphes, zoom, couleurs, repères). Écrit par
   krilla (pur Rust, wasm compris), texte vectoriel en IBM Plex intégrée en
   sous-ensemble ; mise en page du texte par egui, courbes peintes hors
   écran par le panneau lui-même.
6. Intégration dans le lanceur ELEXIA (feature `hydropneu`).
7. Pneumatique (§3.4), par étapes : (a) **fait (17/12/2026)** — catalogue,
   symboles ISO 1219 et espace de travail Pneumatique (éditeur seul) :
   source d'air, FRL, distributeurs 3/2 et 5/2 (orifices ISO 5599 ; 12, 14,
   10 n'apparaissent qu'avec un pilotage pneumatique, ligne de pilotage qui
   s'allonge quand le tiroir coulisse), réducteur de débit unidirectionnel,
   cellules OU et ET, vérins simple et double effet, silencieux. Domaine
   porté par l'orifice : `Pneumatic`, `Hydraulic`, ou `Fluid` pour le T, le
   manomètre et le débitmètre (communs aux deux) ; l'air et l'huile ne se
   relient pas, même par un T. Échappements 3 et 5 : laissés libres, ils
   s'ouvrent à l'air (triangle ouvert, pas un défaut). Carte « Espace de
   travail » : Hydraulique ou Pneumatique, enregistré dans le `.hpn`
   (`workspace`, omis en hydraulique). Exemple `examples::pneumatique1`
   (5/2 à bouton-poussoir, réglage de vitesse à l'échappement) ;
   simulation refusée tant que le calcul n'est pas écrit ;
   (b) **fait (17/12/2026)** — moteur : un nœud où arrive un orifice
   pneumatique conserve la masse d'air (isotherme, `AirSettings` : 20 °C,
   distributeur 2 L/(s·bar), b = 0,3, source 10, anti-retour 1, silencieux
   3, tube 5 cm³, volume mort 2 cm³, piston 0,3 kg, frottements 20 N·s/m et
   10 N) ; orifices ISO 6358 (sonique, ellipse, laminaire au-delà de
   r = 0,995) ; étranglement de S mm² → C = S/5 L/(s·bar) ; source derrière
   sa conductance ; FRL à décharge ; cellules OU / ET par bille lissée sur
   la plage du régulateur ; vérins : débit massique ρ A v, effort sur les
   pressions relatives. Débits affichés en L/min normaux (ANR,
   ρ₀ = 1,185 kg/m³). Validé à ±2 % (`sim/air_tests.rs`) : remplissage
   sonique d'1 L (0,798 bar en 0,5 s pour 0,799), débit d'un étranglement
   de 1 mm² sous 7 bar (96,0 L/min pour 96,2), vitesse réglée à
   l'échappement d'un Ø 32/12 avec 1 mm² : 288,6 mm/s sous 6 comme sous
   4 bar (C ρ₀ r T / A, sans la pression), fond à la pression du FRL en
   fin de course, charge de 30 kg levée à 4 bar et pas à 3,5 bar, tables de
   vérité OU / ET. Paramètres du calcul propres à l'espace de travail ;
   couleurs des conduites sur la pression du réseau ;
   (c) **fait (17/12/2026)** — distributeurs automatiques : un pilotage
   bascule au-dessus de 2 bar (réglable) et retombe 0,5 bar plus bas ; un
   galet est actionné par la tige d'un vérin choisi dans les propriétés, à
   2 mm de la fin de course (a1) ou du fond (a0). Un seul signal : sa case ;
   aucun : la case du ressort, sinon la position gardée (bistable). Le
   calcul manœuvre ces distributeurs et l'application recopie leur case à
   chaque milliseconde (animation, courbes). Menu Fichier → « Ouvrir un
   exemple » : montage 1 hydraulique, pneumatique 1 (commande directe,
   vitesse réglée), 2 (bimanuelle, cellule ET), 3 (aller-retour
   semi-automatique A+ A−, capteurs a0 et a1 à galet). Validé : la
   bimanuelle ne sort qu'avec les deux boutons et rentre dès qu'on en
   lâche un ; une impulsion sur m donne un seul aller-retour, le bouton
   maintenu des cycles successifs. Repère d'un distributeur décalé du
   corps qui glisse ;
   (d) **fait (17/12/2026)** — propriétés et compte rendu : efforts
   théoriques d'un vérin sous la pression du réseau (FRL, sinon source),
   section et débit étranglé d'un réducteur (q = S/5 · p₁ abs · 60 L/min
   normaux), came d'un galet, commandes des distributeurs sans commande
   type ; « pilotage » sans « hydraulique » ; section Pneumatique du README.
   La page d'aide d'ELEXIA suivra avec la prochaine montée de révision.
8. **Compléter le matériel** (demande du 17/12/2026 : les quatre lots
   ci-dessous, un commit par lot, chacun avec ses tests de validation contre
   le calcul à la main et un rendu vérifié).
   (a) **fait (17/12/2026)** **Mesures et petits manques** — tachymètre : instrument qui désigne
   dans ses propriétés l'arbre mesuré (pompe, moteur hydraulique ou
   pneumatique, vérin rotatif), comme la came d'un galet, et affiche la
   vitesse en tr/min ; wattmètre hydraulique en ligne (P = p · Q, en W,
   avec p et Q) ; étrangleur bidirectionnel pneumatique (section en mm²).
   Les deux instruments rejoignent les courbes et le compte rendu.
   Validé : P = p · Q au wattmètre (≈ 1150 W au tarage de 100 bar sous
   6,9 L/min), pompe à 1500 tr/min au tachymètre, étrangleur de 1 mm²
   sous 7 bar : 96 L/min normaux dans les deux sens. Le tachymètre vise à
   l'insertion le premier arbre du montage ; instruments réservés à
   l'hydraulique (pas encore de moteur pneumatique).
   (b) **fait (17/12/2026)** **Pneumatique séquentielle** — temporisation pneumatique (3/2
   temporisé : pilotage à travers un étrangleur réglable dans un volume
   interne, basculement au seuil, retour rapide par clapet) ; galet
   escamotable (actionné seulement quand la tige se déplace vers lui :
   impulsion, pour lever les signaux bloquants) ; distributeur 5/3
   (centres fermé, à l'échappement, sous pression) ; soupape
   d'échappement rapide ; réservoir d'air ; générateur de vide et
   ventouse (effort de maintien). Montages : cycle continu A+ A−
   (sélecteur à levier), A+ B+ A− B−, A+ B+ B− A− avec galets
   escamotables, temporisation en fin de course.
   Réalisé : la temporisation se monte comme sur le symbole ISO (réducteur
   de débit, réservoir d'air, 3/2 piloté), dans le montage 4 ; galet
   escamotable = option de la came (actionné à moins de 8 mm de sa fin de
   course quand la tige va vers lui à plus de 5 mm/s), trait oblique sur
   le symbole ; 5/3 à trois centres, pilotage centré par ressorts ;
   soupape d'échappement rapide ; générateur de vide (-0,88 bar dès 4 bar
   d'alimentation) et ventouse (effort de maintien, « tient » ou
   « lâche » sur le schéma). Validé : pente de remplissage d'un réservoir
   de 1 L, tige arrêtée au centre fermé, réservoir vidé par l'orifice 3 de
   la soupape, vide et effort de 110,6 N pour Ø 40, séquences
   A+ B+ A− B− et A+ B+ B− A− dans l'ordre (et bloquée sans galets
   escamotables), cycle continu avec un arrêt de 0,79 s en fin de course
   (V Δp / (r T C ρ0 p₁)). Exemples 4, 5 et 6 au menu.
   (c) **fait (17/12/2026)** **Hydraulique complémentaire** — pompe à
   cylindrée variable (cylindrée réglable, compensation de pression
   facultative) ; valve d'équilibrage (charge motrice retenue, ouverture
   assistée par le pilotage) ; diviseur de débit ; vérin rotatif (angle,
   couple) ; robinet d'arrêt à ouverture réglable ; distributeur 4/3 à
   pilotage hydraulique (orifices X et Y).
   Réalisé : le compensateur annule la cylindrée sur la bande de
   dépassement sous son tarage ; la valve d'équilibrage s'ouvre quand
   p(vérin) + rapport × p(X) atteint le tarage, clapet libre vers le
   vérin ; le diviseur est à engrenages (deux éléments sur un arbre,
   inconnue de vitesse, fuites de 2 % à 1500 tr/min sous 100 bar : écart
   de quelques % sous des charges très inégales, comme un vrai) ; le vérin
   rotatif a pour états l'angle et la vitesse, butées aux deux bouts, et
   sa palette suit l'angle sur le schéma (courbe « Angle ») ; un 4/3
   piloté bascule à 5 bar et retombe à 4 bar. Exemples hydrauliques 2
   (équilibrage), 3 (pompe variable compensée, robinet de manomètre), 4
   (diviseur), 5 (vérin rotatif, 4/3 piloté par un petit 4/3 à centre
   flottant). Validé : 80 bar tenus sans débit au limiteur, débit moitié à
   50 % ; descente au débit de la pompe côté tige sans cavitation (chute
   à 93 mm/s et chambre à -0,9 bar si la valve est ouverte par la charge
   seule) ; vérins à 4 % l'un de l'autre sous 15 et 76 bar, partage 70/30
   suivi ; 414 °/s et 12,6 bar pour 20 N·m, recentrage au relâché.
   (d) **fait (17/12/2026)** **Électro-hydraulique et électropneumatique** — domaine électrique
   sur le même schéma : alimentation 24 V (+ et 0 V), boutons et
   interrupteurs (contact NO ou NF), relais (bobine K et contacts qui la
   désignent), fins de course électriques (came sur un vérin, comme un
   galet), pressostat (seuil sur une conduite), bobines Y de
   distributeurs (commande électroaimant qui désigne sa bobine). Calcul :
   à chaque pas, logique des contacts (chemins conducteurs entre + et
   0 V, relais jusqu'à stabilité), puis manœuvre des distributeurs ;
   fils colorés selon leur état. Montages : commande directe et indirecte
   d'un vérin par électrovanne, auto-maintien, aller-retour par fins de
   course.
   Réalisé : réseau de bornes par union des fils (une borne reçoit
   plusieurs fils), contacts fermés réunis, potentiel + / 0 V / flottant
   par réseau ; une charge (bobine de relais, bobine Y, voyant) est
   alimentée quand ses deux bornes sont l'une au + et l'autre au 0 V ;
   point fixe sur les relais (ou cycle, si un relais bat) ; un court-circuit
   n'alimente rien et s'affiche. Le pressostat a un écart de 5 % (0,2 bar
   au moins). Exemples électropneumatiques 1 à 4 et électrohydraulique 1
   (4/3 Y1/Y2 centré par ressorts, pressostat B1 à 80 bar et voyant H1).
   Validé : sortie et rentrée selon l'appui, maintien jusqu'à l'arrêt
   (l'arrêt l'emporte sur la marche), retour en fin de course sans
   redémarrage, voyant allumé en butée et tenu au centre tandem.
   Ajoutés le 26/12/2026, à la demande de Cédric (tout-ou-rien d'abord,
   proportionnel plus tard) : électrohydraulique 2 (va-et-vient continu,
   K1 marche, K2 sens, arrêt en pleine course), 3 (presse : pièce à 60 mm,
   retour à 80 bar, 62 kN relevés) et 4 (2/2 de mise à la bâche : 0,3 bar
   à la pompe au repos, 100 bar en butée ; K1 et K2 se verrouillent).
   Espaces de travail Électrohydraulique et Électropneumatique ajoutés le
   31/12/2026 : le fluide (`Workspace::fluid`) y est séparé de la commande
   électrique (`Workspace::is_electrical`).
   Relais temporisé (KT) ajouté le 31/12/2026 : au travail ou au repos,
   durée comptée en temps simulé, pas de calcul arrêté sur l'échéance
   (durée exacte quel que soit le pas). Une coupure (ou un retour du
   courant, au repos) avant la fin efface le départ. Un relais
   temporisé réagit après les relais ordinaires, une fois ceux-ci stables :
   une bobine reprise au même instant par un relais ordinaire n'est pas
   coupée ; si K et KT changent ensemble, K agit le premier, et une reprise
   par un autre KT arrive trop tard (la durée repart). Un relais qui bat sans
   fin ne termine aucune durée. Électrohydraulique 5 :
   serrage à 80 bar tenu 3 s, puis retour.
   Limite connue : en marche, une valeur tapée au clavier s'applique à chaque
   chiffre. Un seuil de pressostat passe ainsi par « 1 » avant « 100 » et peut
   enclencher un relais auto-maintenu ; seule la durée d'un KT est protégée.
