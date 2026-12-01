---
date: 2026-08-16
formerly: ADR-0011
---

# Trois réglages limitent ce qu'un joueur propose, fermés par défaut

Trois réglages gouvernent ce qu'un joueur met à l'échange : la visibilité de sa collection, les
binders qu'il a ouverts, et ses filtres par rareté avec leurs exemplaires gardés.

La collection est privée par défaut, et aucun binder ni aucune rareté n'est ouvert par défaut : un
joueur ne propose rien tant qu'il n'a rien décidé. Le défaut fermé a été préféré au défaut ouvert
parce qu'un réglage de confidentialité ne doit jamais s'appliquer rétroactivement à des données déjà
exposées.

## Conséquences

- Une carte proposée en quantité nulle est indiscernable, pour un tiers, de l'absence de la carte :
  qu'il cible un joueur privé, un joueur inexistant ou un joueur qui ne propose rien, le tiers voit la
  même chose que si le joueur n'avait pas la carte. Demander une carte non proposée revient à demander une carte que
  le joueur n'a pas, sans révéler son réglage.
- Ces réglages ne s'appliquent jamais à la vision qu'un joueur a de sa propre collection.
- Ils portent sur l'état au moment de la lecture : un trade déjà engagé n'est pas invalidé
  rétroactivement quand une carte cesse d'être proposée, et retirer une carte d'un trade reste
  toujours possible.
