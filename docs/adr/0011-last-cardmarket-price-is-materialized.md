---
date: 2026-09-04
status: amended by PDR-0008
formerly: ADR-0013
---

# Le dernier prix connu d'une carte est matérialisé, et l'ordre de rafraîchissement est contraignant

« Le dernier prix Cardmarket d'une carte » était recalculé à chaque requête sur un relevé de plusieurs
millions de lignes, et la seule source pré-calculée existante était jointe aux collections : elle ne
connaissait que les cartes possédées par quelqu'un, et ne pouvait donc pas servir de prix de
référence. Le calcul est désormais matérialisé indépendamment de toute possession, et la vue des
collections s'y adosse au lieu de le refaire.

_Amendé par le PDR-0008 : une carte peut exister sans être possédée par personne ; les vues construites
sur la possession ne peuvent plus le supposer._

Le dernier prix de chaque produit Cardmarket est porté par une vue dédiée, rafraîchie uniquement après
l'import de prix. La Recherche et les vues de prix s'y adossent au lieu de reparcourir tout le relevé. Les
flux de collection, qui ne changent pas les prix, se rafraîchissent ainsi beaucoup plus vite.

Le prix n'est plus lu en temps réel : c'est la contrepartie assumée de la matérialisation.

## Conséquences

- **L'ordre de rafraîchissement est porteur de sens** : après un import de prix, la vue du dernier prix par
  produit, puis la source des derniers prix par carte, puis celle des collections. Les flux de collection ne
  rafraîchissent que les deux dernières. L'ordre inverse ne lève aucune erreur et sert simplement des
  prix en retard d'un cycle — une régression entièrement silencieuse, à couvrir par un test.
- Les sources par carte dépendent aussi du catalogue, dont les identifiants externes sont résolus par des
  flux distincts : elles doivent être rafraîchies à chacun de ces flux, pas seulement à l'import de prix.
- Un échec de rafraîchissement n'invalide jamais les données déjà écrites, mais doit remonter à
  l'observabilité : son seul symptôme visible serait sinon une source figée servant des prix périmés
  indéfiniment.
- Le prix étant indépendant de la langue, la clé de cette source l'ignore — elle ne peut donc pas
  servir à décider qu'une carte existe, ce contrôle devant rester discriminant sur l'identité complète.
