---
date: 2026-08-08
formerly: ADR-0008
---

# Une carte est réservée dès qu'une partie accepte le trade

Une carte est réservée lorsqu'elle figure dans un trade qu'au moins une partie a accepté. Quand un
trade est accepté pour la première fois, tous les autres trades actifs partageant une de ses cartes
sont abandonnés : un exemplaire n'est engagé que dans un échange à la fois.

## Conséquences

- La réservation est une simple information : elle n'est pas déduite de la quantité proposée et ne la
  diminue pas.
- Sur l'écran d'un trade, la réservation ne se lit pas carte par carte — elle découle directement du
  statut du trade affiché.
