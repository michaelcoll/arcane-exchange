---
date: 2026-08-16
formerly: ADR-0011
---

# La quantité proposée est la règle unique d'exposition à un tiers

Plutôt que de laisser chaque endpoint combiner à sa façon les trois réglages de PDR-0006, ils sont
réduits à une seule grandeur — la quantité proposée d'un joueur pour une carte — définie une fois et
consommée partout : recherche, offres, suggestion de joueurs, ajout d'une carte à un trade.

## Conséquences

- Les trois réglages changent en dehors des imports : toute forme de pré-calcul doit refléter un
  changement de réglage sans attendre le prochain import.
