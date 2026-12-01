---
date: 2026-11-28
formerly: ADR-0028
---

# Les Références de produit viennent de MTGJSON, avec les images TCGplayer

Pour afficher l'image d'un produit scellé, il faut savoir de quel produit précis il s'agit : un
achat scellé est désormais relié à une Référence de produit. Ce catalogue est chargé chaque jour
depuis MTGJSON, et non depuis Cardmarket. Le catalogue public de Cardmarket (`products_nonsingles`)
ne contient pas d'image, et son CDN d'images refuse les accès hors du site. MTGJSON, lui, donne pour
chaque produit son set, son type et ses identifiants externes : l'id Cardmarket donne la valeur du
scellé grâce au price guide qu'on importe déjà, et l'id TCGplayer donne l'image, publique sur le CDN
TCGplayer.

Comme les images de cartes (ADR-0015), les images sont téléchargées et servies par la plateforme :
les clients ne chargent jamais rien chez TCGplayer.

## Conséquences

- Le CDN TCGplayer n'est pas une API documentée : il peut changer ou se fermer, et son usage reste
  toléré plutôt qu'autorisé. Les images déjà téléchargées restent servies.
- L'image montre l'emballage américain, quelle que soit la langue du produit acheté.
- Un produit sans id TCGplayer n'a pas d'image, et un produit sans id Cardmarket n'a pas de valeur
  du scellé. On ne complète pas ces ids par un rapprochement de noms.
