---
date: 2026-08-08
formerly: ADR-0008
---

# La réservation d'une carte est dérivée, jamais stockée

La réservation d'une carte (PDR-0003) n'est portée par aucune colonne : elle se lit en interrogeant
les trades. Le stocker aurait créé une donnée à maintenir en cohérence à chaque transition —
acceptation, modification qui ramène en négociation, abandon, abandon en cascade — avec autant
d'occasions de laisser une carte réservée par un trade mort.

## Conséquences

- Abandonner un trade ou le ramener en négociation libère les cartes sans aucune écriture dédiée.
- Sans état stocké, l'abandon en cascade des autres trades (PDR-0003) est la seule garantie qu'un
  exemplaire n'est engagé que dans un échange à la fois.
