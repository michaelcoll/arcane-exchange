---
date: 2026-08-16
status: amended by PDR-0008
formerly: ADR-0010
---

# Le binder distingue les exemplaires d'une même carte

L'export ManaBox indique dans quel classeur chaque exemplaire est rangé. Cette information est
conservée : une même carte rangée dans deux classeurs différents donne deux exemplaires distincts
pour un même joueur.

C'était la condition pour qu'un joueur puisse un jour n'ouvrir à l'échange qu'une partie de sa
collection. Fusionner les exemplaires comme auparavant aurait effacé la seule information permettant
de distinguer ce qui est proposé de ce qui est gardé.

## Conséquences

- Les binders ne sont ni créés, ni renommés, ni supprimés par la plateforme. L'import fait foi, et un
  binder disparu d'un nouvel export emporte les sélections d'échange qui le visaient.
  _Amendé par le PDR-0008 : cette conséquence ne tient plus. Le joueur crée, renomme et supprime ses
  binders depuis la plateforme, qui fait foi pour sa collection._
