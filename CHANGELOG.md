# Journal des changements

Format [Keep a Changelog](https://keepachangelog.com/fr/1.1.0/). Reconstitué le 28/12/2026 d'après le journal Git. Aucune version n'a été étiquetée : le numéro du projet est 0.1.0 depuis le début.

## [Non publié]

### Ajouté

- 31/12/2026 : relais temporisé au travail ou au repos, durée réglable, contacts NO et NF, temps restant affiché ; exemple électrohydraulique 5 (serrage maintenu 3 s, puis retour). Un montage qui contient un relais temporisé ne s'ouvre pas dans une version antérieure.
- 31/12/2026 : espaces de travail Électrohydraulique et Électropneumatique (composants électriques sous la main, distributeurs posés avec des électroaimants, exemples ouverts dans leur espace) ; message clair pour un fichier dont l'espace de travail ou un composant est inconnu. Un montage enregistré dans un de ces espaces ne s'ouvre pas dans une version antérieure.
- 26/12/2026 : zoom sur le schéma ; trois exemples d'électrohydraulique ; légende des pressions repliable.
- 25/12/2026 : charge au bout de la tige d'un vérin ; onglet Électricité ; ruban repliable ; rendement du moteur électrique.
- 17/12/2026 : pneumatique (catalogue, symboles, calcul selon ISO 6358, pilotage, galets, exemples).
- 17/12/2026 : matériel complémentaire (tachymètre, wattmètre, étrangleur, pneumatique séquentielle, hydraulique, électropneumatique et électrohydraulique).
- 16/12/2026 : première base. Tracé des conduites, import des fichiers Hydro+Pneu, moteur de simulation, manomètres et débitmètres, courbes avec curseurs, export CSV, compte rendu PDF, mode intégré pour ElexIA, licence MIT.

### Corrigé

- 28/12/2026 : débit d'une conduite tracée depuis un raccord en T, affiché « 0,00 L/min » ; « Basse pression » au lieu de « Pression ambiante (retour) », qui s'affichait aussi sur une conduite d'alimentation.

### Modifié

- 31/12/2026 : dans les propriétés, une valeur tapée au clavier s'applique à la validation (Entrée ou clic ailleurs), plus à chaque chiffre.
- 31/12/2026 : le menu des espaces de travail montre leurs icônes ; la recherche ignore les traits d'union ; un nouveau montage garde l'espace de travail du montage affiché ; changer d'espace de travail s'annule (Ctrl Z) et marque le montage comme modifié.
- 26/12/2026 : légende en pressions relatives.
- 25/12/2026 : liaisons de chaque énergie distinctes à l'arrêt ; étiquette du moteur placée hors de la légende.
- 16/12/2026 : mesures relevées toutes les millisecondes ; butées de vérin raidies.
