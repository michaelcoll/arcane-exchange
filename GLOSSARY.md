# Arcane Exchange

Plateforme d'échange de cartes Magic entre joueurs : chacun importe sa collection, choisit ce qu'il
accepte de mettre à l'échange, cherche les cartes des autres, et négocie des échanges carte contre
carte. L'échange physique et le règlement d'un éventuel écart de valeur se font hors plateforme.

## Language

### Cartes et catalogue

**Impression** :
Une carte telle qu'imprimée dans un set, identifiée par son set et son numéro de collection, toutes
langues confondues. C'est l'unité du Catalogue et le résultat de la Recherche.
_Avoid_ : printing, édition

**Card** :
La définition d'une impression dans une langue — un set, un numéro de collection, une langue. Une
donnée de jeu, sans notion de possession ni de finition.
_Avoid_ : printing, édition, « carte foil » comme entité distincte

**ImpressionId** :
L'identité d'une Impression : la paire set / numéro de collection, sans langue.
_Avoid_ : clé « set-numéro » reconstruite à la main

**CardId** :
L'identité d'une Card : une ImpressionId et une langue (set / numéro de collection / langue). C'est
la seule clé métier d'une carte ; les identifiants des catalogues externes n'en font jamais partie.
_Avoid_ : scryfall_id, cardmarket_id comme identité

**Catalogue** :
L'ensemble des impressions de cartes connues de la plateforme, chargé depuis Scryfall, sans les
tokens et indépendant de la possession : une impression peut y figurer sans que personne ne la
possède. Une entrée est clé par set et numéro, sans langue ; elle ne crée aucune Card. Elle garde
l'URL de l'image Scryfall de l'impression, que le client charge telle quelle : ce n'est pas
l'image d'une Card. C'est ce que parcourt la Recherche, par nom anglais ou français.
_Avoid_ : base de cartes, référentiel

**Recherche** :
La consultation du Catalogue par un joueur, impression par impression : chaque résultat dit combien
d'exemplaires il en possède et combien de joueurs la proposent. À distinguer de la Collection,
qui liste ses exemplaires et n'est pas une recherche.
_Avoid_ : recherche catalogue, recherche de collection

**Possession** (axe de la Recherche) :
Ce que le joueur connecté possède de l'impression, toutes langues et finitions confondues : toutes
les impressions, celles qu'il possède, ou celles qu'il ne possède pas.

**Offre** (axe de la Recherche) :
Ce que les joueurs proposent de l'impression : toutes les impressions du Catalogue, celles
qu'un joueur quelconque propose, ou celles que propose un joueur donné. À distinguer de l'Offre
d'un joueur pour une carte, définie plus bas.

**Finition** :
Le fait qu'un exemplaire soit foil ou normal. Propriété de l'exemplaire possédé ou échangé, jamais de
la Card.
_Avoid_ : variante, version foil

**Image de carte** :
Le visuel d'une Card, une image par face : le recto, et un verso pour les seules cartes à double face
physique (transform, modale, meld). Les cartes split, aventure ou flip n'ont qu'un recto. Une Card
sans image est en attente, jamais en erreur.
_Avoid_ : illustration, scan, visuel Gatherer/Scryfall

**Index de scan** :
La projection compacte du Catalogue que l'app iOS embarque pour reconnaître une carte sans réseau :
une entrée par impression dont le numéro est purement numérique, avec son set, sa rareté, son nom
anglais et, quand Scryfall le connaît, son nom français. Le backend le publie avec
un ETag tiré d'un hash de son contenu.
_Avoid_ : cache de scan, base de scan

**Ligne d'impression** :
Les deux lignes imprimées en bas d'une carte physique depuis 2014 environ : numéro, rareté, set et
langue. Le scanner la lit pour retrouver la Card ; une carte qui n'en porte pas de lisible
s'ajoute par recherche.
_Avoid_ : ligne de collection, collector line

**Source d'image** :
L'origine retenue pour les images d'une Card, par ordre de préférence : Gatherer dans la langue de
la carte, Gatherer en anglais, puis Scryfall. Une source n'est retenue que si elle fournit toutes les
faces : les faces d'une même carte ont toujours la même source. Une vignette Gatherer (image trop
petite) compte comme absente ; Scryfall, dernier recours, est toujours accepté.
_Avoid_ : provider

**Fallback** (d'image) :
Une Card est en fallback quand son image ne vient pas de Gatherer dans la langue de la carte : elle
utilise alors l'image anglaise de la même carte (Gatherer en anglais ou Scryfall), quelle que soit
la langue de la Card. Cette image est partagée par toutes les Cards du même set et numéro en
fallback, et par la Card anglaise : elle ne peut que s'améliorer, jamais se dégrader. Le terme
« fallback » est réservé à ce sens.
_Avoid_ : repli, image de repli, image par défaut

**Set** :
L'édition dont une carte est issue, identifiée par son code et portant un nom complet.
_Avoid_ : extension, bloc

**Rareté** :
Le rang d'une carte parmi cinq valeurs : Common, Uncommon, Rare, Mythic, Special.
_Avoid_ : niveau, tier

**Price guide** :
Les prix de marché d'une carte pour une finition donnée — plancher, tendance, moyenne — toujours
exprimés en centimes et distincts selon la finition. Un prix inconnu est absent, jamais nul.
_Avoid_ : cote, valeur marchande, prix à zéro

**Historique de prix** :
La série des prix de marché d'une carte, jour par jour, sur une période. À distinguer de l'historique
de valeur d'une collection, qui agrège prix et quantités possédées pour un joueur.

**Taux d'inclusion** :
La part des decks Commander recensés par EDHREC qui jouent une carte, parmi ceux dont l'identité de
couleur permet de la jouer. Le même pour toutes les impressions et toutes les langues d'un nom de
carte. Un taux inconnu est absent, jamais nul. Par exception, la table qui le stocke porte le nom de
la source, `edhrec_inclusion`.
_Avoid_ : popularité, inclusion EDHREC, score EDHREC

### Collection

**Collection** :
L'ensemble des cartes qu'un joueur possède. Toujours privée : seul son propriétaire la consulte en
tant que telle.
_Avoid_ : inventaire, stock

**Collection entry** :
La possession, par un joueur, d'un certain nombre d'exemplaires d'une carte dans une finition donnée
et un binder donné. Porte la quantité, le prix d'achat, qui peut être absent, et la date d'ajout.
_Avoid_ : ligne de collection, possession, card quantity

**Écart depuis l'achat** :
La comparaison, pour un exemplaire, de son prix d'achat à son prix de tendance. Neutre sous 3 % dans
un sens ou dans l'autre ; absent sans prix d'achat positif ou sans prix de tendance, ce qui n'est pas
un écart nul. Indépendant d'un Trade : à ne pas confondre avec le **Delta cash**, qui oppose les deux
côtés d'un Trade.
_Avoid_ : deal, plus-value, bonne affaire

**Achat** :
Une entrée datée, payée ou offerte, par laquelle un joueur enrichit sa collection : un produit
scellé ou une carte à l'unité. Il survit aux exemplaires qu'il a apportés, même cédés depuis par
un Trade : ce qu'il a coûté est la dépense qu'on compare à l'évolution de la valeur de collection.
_Avoid_ : commande, transaction, dépense

**Produit scellé** :
Un booster, une display, un bundle, un pack d'avant-première ou un deck préconstruit acheté fermé.
Son achat porte un prix, qui vaut 0 quand le produit a été offert, et, s'il est relié à une
Référence de produit, en tient son type, son set et son nom ; sinon le joueur les saisit. Il reçoit, au fil des ouvertures, les exemplaires qu'il
contenait. Sa rentabilité se lit à ce niveau : les exemplaires qui en sortent n'ont pas de prix
d'achat propre.
_Avoid_ : pack, sealed, boîte

**Produit ouvert** :
Un produit scellé auquel au moins un exemplaire est rattaché. Tant qu'aucun ne l'est, il reste
fermé, même si le joueur l'a ouvert en vrai.
_Avoid_ : produit entamé, produit scanné

**Référence de produit** :
Un produit scellé tel que vendu dans le commerce, indépendamment de tout achat : la « Foundations
Play Booster Display », un deck Commander précis. Elle donne au produit scellé qui y est relié son
type, son set, son nom, son image et sa valeur du scellé.
_Avoid_ : produit du catalogue, modèle de produit, SKU

**Valeur du scellé** :
Le prix de tendance Cardmarket actuel d'une Référence de produit fermée. Absente quand la référence
n'a pas de prix Cardmarket.
_Avoid_ : cote du scellé, prix du booster

**Rentabilité** :
Pour un produit scellé, son prix face à une valeur actuelle : la valeur du scellé tant qu'aucun
exemplaire n'y est rattaché, puis la valeur de tendance de son contenu dès la première ouverture.
Absente, et non nulle, pour un produit fermé sans valeur du scellé, et pour un Produit ouvert
dont aucune carte n'a de prix de tendance. Sans pourcentage pour un produit offert.
_Avoid_ : ROI, bénéfice

**Lot de scan** :
Les cartes reconnues par la caméra au cours d'une séance, en attente de correction et de
validation. Rien n'entre dans la collection avant la validation du lot, qui peut être rattaché à un
achat de produit scellé.
_Avoid_ : scan (seul), session, panier

**Valeur de collection** :
La somme, pour un joueur et à une date, du prix de tendance de chaque exemplaire qu'il possédait ce
jour-là, dans sa finition. Sa série jour par jour forme l'historique de valeur de la collection.
_Avoid_ : cote de collection, patrimoine, total

**Binder** :
Le classeur physique dans lequel un joueur range des exemplaires. Le joueur le crée, le renomme, le
supprime et y déplace ses exemplaires depuis la plateforme, qui fait foi pour sa collection.
_Avoid_ : classeur, dossier, deck

**Import** :
Le remplacement intégral de la collection d'un joueur à partir d'un export ManaBox, réservé au
chargement initial ou à une remise à zéro explicite : la plateforme fait foi ensuite. Asynchrone,
suivi par son état, sa progression et ses erreurs de ligne.
_Avoid_ : synchronisation, upload

**Export** :
Le fichier CSV, au format d'un export de collection ManaBox, qui reprend toute la collection d'un
joueur, réservées comprises : une ligne par carte, finition et **Binder**. Il sert de sauvegarde ou
de retour vers ManaBox, et réimporté il redonne les mêmes exemplaires. Synchrone, refusé pendant un
**Import**.
_Avoid_ : téléchargement, dump

**Proxy** :
Une reproduction non officielle d'une carte, déclarée comme telle dans ManaBox. Un proxy n'est pas
un exemplaire : il n'entre jamais dans une collection, n'a pas de valeur et ne s'échange pas.
L'import l'écarte silencieusement.
_Avoid_ : copie, fausse carte, contrefaçon

**Token** :
Une carte de jeton imprimée par Wizards, simple ou double face. Un token n'est pas un exemplaire :
faute de lien fiable avec son produit Cardmarket, il n'aurait pas de valeur. Il n'entre jamais dans
une collection, et l'import l'écarte silencieusement, comme un **Proxy**.
_Avoid_ : jeton, carte annexe

**Vitrine** :
Les cartes les plus chères présentes dans les collections de la plateforme, toutes collections
confondues, montrées publiquement à un visiteur non connecté. Elle ne dit jamais qui possède une
carte, ni en combien d'exemplaires, et ne tient pas compte des réglages de mise à l'échange : une
carte d'une collection `private` peut y figurer.
_Avoid_ : mur de cartes, cartes vedettes, sélection

### Mise à l'échange

**Réglages de mise à l'échange** :
L'ensemble des réglages par lesquels un joueur décide de ce qu'il expose de sa collection : sa
visibilité de collection, ses binders ouverts à l'échange et ses filtres de rareté. Ils portent sur
la collection, pas sur le joueur.
_Avoid_ : règles de trade, trade rules, paramètres du compte

**Visibilité de collection** :
Le réglage par lequel un joueur décide de ce qu'un tiers peut voir de sa collection : `public` (tout),
`trade` (ce que ses réglages de mise à l'échange retiennent) ou `private` (rien). `private` par défaut.
_Avoid_ : confidentialité, mode privé

**Binder ouvert à l'échange** :
Un binder que le joueur a coché comme éligible à l'échange. Aucun binder n'est coché par défaut.
_Avoid_ : binder actif, binder public

**Binder de réception** :
Le binder où arrivent les cartes reçues par Transfert, choisi par le joueur dans ses réglages. À défaut
de choix, ou si le binder choisi a été supprimé, c'est un binder nommé `trades`, créé à la première
réception et fermé à l'échange. C'est aussi le binder proposé quand le joueur ajoute une carte à la
main ou valide un lot de scan ; sans choix de sa part, l'ajout ou le lot propose de ne ranger les
cartes dans aucun binder.
_Avoid_ : binder d'arrivée, inbox, binder par défaut, binder de vente

**Filtre de rareté** :
Le réglage, par rareté, indiquant si elle est ouverte à l'échange et combien d'exemplaires le joueur
garde systématiquement pour lui. Toute rareté est fermée par défaut.
_Avoid_ : règle de trade, quota

**Quantité proposée** :
Le nombre d'exemplaires d'une carte qu'un joueur offre réellement à un tiers, une fois appliqués sa
visibilité, ses binders ouverts et ses filtres de rareté. Seule mesure qui gouverne l'exposition d'une
carte à un tiers. Une quantité proposée nulle est, pour un tiers, indiscernable de l'absence de la
carte.
_Avoid_ : quantité disponible, quantité échangeable

**Offre** :
La proposition implicite d'un joueur pour une Card dans une finition donnée : sa quantité proposée
et un prix de vente. Un joueur qui propose une impression en plusieurs langues ou finitions fait
autant d'offres. Il n'existe pas d'acte de « mise en vente » — une offre se déduit de la collection et des
réglages.
_Avoid_ : annonce, listing, mise en vente

**Owner count** :
Le nombre de joueurs distincts, le joueur connecté compris, qui proposent une impression, toutes
langues et finitions confondues. C'est la seule information d'audience exposée par la recherche —
jamais la liste nominative des possesseurs.
_Avoid_ : nombre de possesseurs, popularité

### Échange

**Trade** :
Une négociation entre exactement deux joueurs, portant sur des cartes des deux côtés. L'échange
physique et le règlement d'un écart de valeur ont lieu hors plateforme.
_Avoid_ : transaction, deal, offre

**Initiateur** / **Répondant** :
Les deux parties d'un Trade : celui qui l'a ouvert et l'autre. Le rôle sert à identifier qui a agi, il
ne confère aucun privilège — les deux parties ont exactement les mêmes droits sur le Trade.
_Avoid_ : acheteur/vendeur, demandeur/propriétaire

**Trade actif** :
Un Trade encore en cours entre deux joueurs, par opposition aux états terminaux. Il n'en existe jamais
plus d'un par paire de joueurs, quel que soit le sens dans lequel il a été ouvert.
_Avoid_ : trade ouvert, négociation en cours

**Carte réservée** :
Une carte engagée dans un Trade qu'au moins une partie a accepté. La réservation se lit dans la
collection de son propriétaire ; elle n'est pas une action, elle découle de l'état du Trade. La
quantité possédée d'une carte, dans une finition et tous binders confondus, ne peut pas descendre sous
la quantité engagée par les Trades acceptés : déplacer une carte réservée d'un binder à un autre reste permis.
_Avoid_ : carte bloquée, carte verrouillée

**Delta cash** :
L'écart de valeur entre les deux côtés d'un Trade. Purement informatif : il est affiché, jamais réglé
par la plateforme.
_Avoid_ : soulte, paiement, balance à payer

**Transfert** :
Le passage des cartes d'un Trade de la collection de leur propriétaire à celle de l'autre partie, au
moment où les deux parties ont confirmé l'échange physique. Il découle de l'état du Trade : aucun
joueur ne le déclenche.
_Avoid_ : mouvement, livraison

**Note** :
L'appréciation, de une à cinq étoiles, que chaque partie porte sur l'autre à l'issue d'un Trade.
Optionnelle : une partie peut **passer la notation**, ce qui compte comme une réponse (enregistrée
comme 0) et non comme une note de zéro étoile. Non modifiable une fois donnée ou passée.
_Avoid_ : avis, review, score, « note de 0 »

### Joueurs

**Joueur** :
Un utilisateur de la plateforme, désigné publiquement par son **username**. Le username est le seul
identifiant de joueur que l'API expose et que les clients manipulent.
_Avoid_ : compte, membre, identifiant utilisateur en surface publique
