---
date: 2026-08-16
formerly: ADR-0010
---

# Le binder est une propriété de l'exemplaire possédé, pas de la carte

Pour qu'un joueur puisse n'ouvrir à l'échange qu'une partie de sa collection (PDR-0005), le binder
indiqué par l'export ManaBox est conservé sur l'entrée de collection, et non ajouté à l'identité de
la carte : un joueur a une entrée par carte et par binder.

## Conséquences

- Toute lecture qui présente « une carte d'un joueur » doit agréger ses entrées : quantités sommées et
  plafonnées explicitement, prix d'achat moyenné par les quantités des exemplaires qui en ont un, date d'ajout la plus ancienne.
  Une lecture non agrégée est un défaut, pas une variante.
- Une entrée peut n'avoir aucun binder : l'unicité d'une entrée doit traiter cette absence comme une
  valeur à part entière.
