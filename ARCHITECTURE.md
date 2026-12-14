# Architecture

Vue d'ensemble technique d'Arcane Exchange. Ce document donne les points structurants et les
décisions qui ne se devinent pas en lisant le code ; les détails (signatures, colonnes, endpoints)
se lisent directement dans les sources et dans les documents générés.

Pour le vocabulaire métier, voir [GLOSSARY.md](GLOSSARY.md) ; pour les décisions de conception,
[docs/adr/](docs/adr/) (architecture) et [docs/pdr/](docs/pdr/) (produit).

## Vue d'ensemble

Un backend Rust unique sert trois clients via une seule API HTTP :

```
                       ┌──────────────────────────┐
frontend (Nuxt SPA) ───┤                          │  Postgres
ios-app (SwiftUI)  ────┤  backend Rust (axum)     ├── (SQLx, migrations au démarrage)
                       │                          │
                       └────────────┬─────────────┘
                                    │ appels sortants
                       Cardmarket · Scryfall · Gatherer · EdhRec · Clerk (JWKS)
```

Chaque application vit dans son propre dossier (`backend/`, `frontend/`, `ios-app/`) ; ce qui est
partagé reste à la racine (`docs/`, `mise.toml`, `docker-compose.yml`, `.env`, la collection Bruno).
Les tâches mise tournent chacune dans le dossier de son application, quel que soit le dossier d'où
on les lance.

- **Backend** : `backend/src/ae/`, binaire `ae`, Axum + SQLx + Postgres.
- **Web** : `frontend/`, Nuxt 4 en **SPA** (`ssr: false`) ; son serveur Nitro sert les assets
  et **proxifie `/api/v1/**` vers le backend** — le navigateur ne parle jamais au backend en direct.
  Il sert aussi les images de cartes sous `/card-images/**` et celles des produits sous
  `/product-images/**`, lues dans le dossier que le backend
  alimente.
- **iOS** : `ios-app/`, SwiftUI, iOS 26+, Swift 6 strict concurrency, iPhone seulement.
- **Base** : un seul schéma Postgres, migrations SQLx dans `backend/migrations/`, appliquées au démarrage du
  backend (pas d'étape de déploiement séparée).

## Backend — Clean Architecture

Trois couches sous `backend/src/ae/`, dépendances strictement unidirectionnelles
(`infrastructure → application → domain`) :

| Couche            | Contenu                                                                                                                                                 |
| ----------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `domain/`         | Types métier purs, invariants, erreurs fonctionnelles. Aucune dépendance technique.                                                                     |
| `application/`    | `use_case.rs` (traits = contrat entrant), `repository.rs` / `caller.rs` / `token_validator.rs` (traits = ports sortants), `service/` (implémentations). |
| `infrastructure/` | `adapter_in/` (contrôleurs HTTP + DTO), `adapter_out/` (`repository/` SQLx, `caller/` HTTP, `clerk_token_validator_adapter.rs` JWT Clerk).              |

Points structurants :

- **Ports & adapters** : chaque service ne connaît que des traits. Tout est injecté en
  `Arc<dyn Trait>` et câblé au seul endroit qui connaît le monde concret, `infrastructure.rs`
  (`create_infra`) — c'est le point d'entrée à lire pour comprendre qui dépend de qui.
- **`AppState`** est le conteneur d'injection : un champ par use case, partagé par tous les routeurs.
- **Un dossier par ressource HTTP** côté `adapter_in/` (`controller.rs`, `dto.rs`, `tests.rs`), et
  `application/service/` calque cette arborescence
  ([ADR-0017](docs/adr/0017-application-services-are-grouped-by-http-resource.md)) :
  - chaque use case a son fichier `service/<ressource>/<action>.rs`, où `<ressource>` reprend le nom
    du dossier `adapter_in/` dont le contrôleur l'appelle ; un use case sans route va avec la
    ressource qui le déclenche ;
  - `<action>` est le nom du trait de use case sans le suffixe ni ce que le dossier dit déjà, en
    snake_case (`trade/accept.rs`, `trade_settings/add_binder.rs`, `trade_settings/get_visibility.rs`) ;
    un trait sans verbe prend `get` (`stats/get.rs`) ; la struct de service garde son nom complet ;
  - le code partagé par les use cases d'une ressource vit dans le module parent
    `service/<ressource>.rs`, et ses fixtures de test dans un module de test de ce parent ; un
    helper utilisé par un seul use case reste dans le fichier de ce use case ;
  - une ressource à un seul use case a quand même son dossier ;
  - `service/` ne contient que des use cases : le reste (worker, file, parsing) vit à la racine
    d'`application/`, ou devient un port et son adapter.
- **Erreurs** : `AppError` est une façade sur trois familles — fonctionnelle (métier/validation),
  authentification, infrastructure. La famille détermine le code HTTP ; `?` traverse les couches
  grâce aux `From` par famille.
- **Configuration** : lue une seule fois au démarrage dans `config.rs` (`Config::from_env()`). Aucun
  autre module ne lit l'environnement.

## Contrats et génération de code

L'API est le point de synchronisation entre les trois applications, et elle est **générée depuis le
backend**, jamais écrite à la main :

- `docs/openapi.yml` est produit par le binaire `generate-openapi` à partir des annotations utoipa
  des contrôleurs ; il reste à la racine, partagé avec le client iOS. La CI vérifie qu'il est à jour.
- Le **client Swift** (`ios-app/APIClient/`) est généré depuis ce même `docs/openapi.yml` et commité.
- Les **types TypeScript** du front (`frontend/app/bindings/`) sont générés par `ts-rs` lors de
  la compilation des tests backend.
- `docs/db.md` est l'ERD généré du schéma.

Conséquence pratique : **tout changement d'API commence dans le backend**, puis se propage par
régénération. Modifier un modèle côté client est toujours une erreur.

## Données

- **Postgres seul** : pas de cache externe, pas de broker. Les files d'attente sont en mémoire
  (canaux Tokio) et les agrégats coûteux sont des vues matérialisées.
- **Vues matérialisées** pour les lectures chaudes (prix courants, collection valorisée) : elles sont
  rafraîchies explicitement après chaque import, jamais en continu. Elles sont donc _stale by
  design_, et en lecture seule.
- **Une vue non matérialisée** dérive, pour chaque joueur, la quantité réellement proposée à
  l'échange à partir de sa visibilité, de ses binders ouverts et de ses filtres de rareté. C'est la
  seule source de l'exposition d'une carte à un tiers.
- **Prix en centimes**, entiers, partout — jamais de flottant.
- **Images de cartes sur disque**, hors de Postgres : des fichiers WebP dans le dossier
  `CARD_IMAGES_DIR`, nommés d'après le CardId dans la langue de l'image
  (`{SET}_{numéro}_{LANGUE}.webp`, `_back` pour le verso). Une carte en fallback lit le fichier de
  la carte anglaise, partagé. La base ne retient que la source retenue (`card.image_source`,
  `NULL` = en attente). Le dossier est une donnée à sauvegarder au même titre que la base
  (ADR-0015).
- **Images de cartes dans l'API** : `image_url` et `image_back_url`, des chemins relatifs au front
  (`/card-images/FDN_1_EN.webp?v=gatherer`), `null` pour une carte en attente ou sans verso. Ils se
  déduisent de `card.image_source`, lue sur `card` plutôt que dans `mv_card_prices` pour qu'une image
  apparaisse dès son téléchargement. La version est l'origine du fichier (`gatherer` | `scryfall`) :
  les cartes qui partagent une image partagent son URL. Seule exception, la Recherche : une impression
  sans image téléchargée porte l'URL Scryfall du Catalogue, que le client charge telle quelle (la CSP
  du front autorise `cards.scryfall.io`). Une carte sans image, ou dont l'image ne charge pas, montre
  un dos de carte générique embarqué (`public/card-back.webp` côté web, asset catalog côté iOS).
- **SQLx en mode vérifié à la compilation** : les requêtes sont validées contre une base réelle, et
  la métadonnée `backend/.sqlx/` est commitée pour que les builds release/CI se fassent hors ligne.

## Traitements asynchrones

Tout tourne dans le même processus que l'API, sans ordonnanceur externe :

- **Import de collection** : l'endpoint parse le CSV, crée l'import en base, puis remet le travail à
  un worker via un canal Tokio et répond immédiatement. Le client suit l'avancement en interrogeant
  l'état de l'import. Au démarrage, les imports restés actifs d'un process précédent sont marqués en
  échec.
- **Enrichissement des cartes** (images de cartes, taux
  d'inclusion EDHREC) : une
  `EnrichmentQueue` générique par source (`application/enrichment_queue.rs`) possède le
  canal, l'ensemble des cartes en file (une carte n'y est jamais deux fois) et le rafraîchissement
  des vues quand la file se vide. Chaque source n'est qu'un `Enricher` (cartes en attente +
  résolution d'une carte) ; une nouvelle source coûte un `Enricher`.
- **Rafraîchissement des vues de prix à la demande** : `CardPricesRefresher`
  (`application/card_prices_refresher.rs`, derrière le port `CardPricesRefreshRequester` de
  `repository.rs`) reçoit des demandes sans jamais bloquer l'appelant et les
  regroupe : un seul rafraîchissement à la fois, et les demandes reçues pendant qu'il tourne n'en
  déclenchent qu'un de plus. Un échec est journalisé et n'échoue pas l'appelant. L'import et
  l'import des prix gardent leur rafraîchissement synchrone.
- **Images de cartes** : l'`Enricher` d'images essaie Gatherer dans la langue de la carte, Gatherer
  en anglais, puis Scryfall, et garde la première source qui fournit toutes les faces assez larges.
  Seul un « introuvable » fait passer à la source suivante ; une erreur technique laisse la carte en
  attente, reprise au prochain import. Sans image dans sa langue, une carte est en fallback sur
  l'image anglaise partagée : réutilisée si elle vient déjà de Gatherer, remplacée seulement par une
  meilleure, et toutes les cartes qui la partagent sont alors alignées. Une image enregistrée n'est
  jamais retéléchargée automatiquement : `POST /maintenance/update-card-images` remet en file les
  cartes en fallback et celles en attente.
- **Taux d'inclusion EDHREC** : indexé par nom anglais de carte (ADR-0022), une carte par nom en
  file, 4 cartes en parallèle et au plus 5 requêtes par seconde vers EDHREC (1 par seconde après un
  429 ou un 503). Une nouvelle carte est mise en file si son nom n'a pas encore de taux ; une tâche
  planifiée hebdomadaire (cron in-process, dimanche) ou `POST /maintenance/update-inclusion-rates`
  remet en file tous les noms présents en collection. Un 404 ou une erreur n'écrit rien : le taux
  existant est conservé et le nom retenté au passage suivant.
- **Import des prix** : tâche planifiée (cron in-process) toutes les 12 heures.
- **Chargement du catalogue** : tâche planifiée quotidienne (cron in-process) ou
  `POST /maintenance/update-catalog`, un seul à la fois. Le bulk Scryfall `all_cards` (~2 Go décompressé)
  est lu en flux, ligne par ligne, par le `ScryfallCaller` ; les règles (tokens écartés, une impression par
  set et numéro) vivent dans le use case. Le catalogue remplace l'ancien en une transaction en fin de
  lecture : un échec le laisse intact. Il ne crée aucune Card et n'alimente aucune file.
- **Références de produit** (ADR-0023) : tâche planifiée quotidienne (cron in-process) ou
  `POST /maintenance/update-product-references`. Le `MtgJsonCaller` lit `SetList.json` ; le use case
  garde les cinq types de produit scellé des sets connus, upsert les références et supprime celles qui
  ont disparu de MTGJSON, sauf si un achat y est relié (elles sont alors marquées retirées). Il met
  ensuite en file l'enrichissement des images : une `Enricher` télécharge via le `TcgPlayerCaller`
  l'image 1000×1000 de chaque référence sans image qui a un id TCGplayer, la réencode en WebP et
  l'écrit sous `{uuid}.webp` dans le dossier des images de cartes. Un « introuvable » ou une erreur la
  laisse sans image, remise en file au prochain rafraîchissement. Nitro la sert sous
  `/product-images/**`.
- **Index de scan** : projection du catalogue servie par `GET /catalog/scan-index`, en JSON gzip avec
  un ETag tiré d'un hash de son contenu. Il est construit une fois, gardé en mémoire, et régénéré
  depuis la table au démarrage puis à la fin de chaque chargement réussi du catalogue ; tant qu'aucun
  catalogue n'est chargé, l'endpoint répond 503.

Corollaire : le backend est **stateful en mémoire** (files, dédup, index de scan). Il n'est pas conçu pour tourner
en plusieurs répliques en l'état.

## Authentification

- **Clerk est la seule autorité d'authentification.** Le backend ne stocke aucun mot de passe et
  n'émet aucun jeton.
- Les clients obtiennent un JWT Clerk et l'envoient en `Authorization: Bearer`. Le backend le valide
  avec les clés publiques (JWKS) de l'instance Clerk.
- La table des utilisateurs est un **miroir local** du strict nécessaire (identifiant, pseudo), pas
  une source de vérité.
- Un extracteur de requête porte l'authentification : **un handler qui le déclare est protégé, un
  handler qui ne le déclare pas est public.** Seuls la maintenance, l'autocomplétion d'utilisateurs,
  le catalogue des sets, les statistiques globales (`GET /stats`) et la Vitrine (`GET /showcase`)
  sont publics.

## Clients

Les deux clients consomment la même API et partagent le même langage métier, mais **ne partagent pas
de code**. La maquette (non versionnée) sert de référence visuelle commune ; chaque client l'adapte à
ses idiomes plutôt que de la transposer littéralement.

- **Web** — Nuxt 4 / Vue 3 / Tailwind. Tous les appels API passent par `useApi` : `apiCall` injecte
  le jeton, `publicApiCall` n'en envoie aucun pour les endpoints publics (comme `/stats`, lu par le
  footer hors session). Un composable de service par ressource (`use<Ressource>Service`), au contrat
  fixe : chaque fonction rend une `Promise<T>` (`T` issu des bindings générés) et lève un `ApiError`
  (ADR-0016) ; un service ne connaît ni `useAsyncData`, ni clé de cache, ni `MaybeRefOrGetter`.
  L'appelant (page ou composant) porte `useAsyncData` et choisit sa clé ; un comportement réactif
  non trivial va dans un composable dédié (`useSearchSets`). Thème sombre par défaut, jetons de
  design en variables CSS.
- **iOS** — SwiftUI + `@Observable`, un dossier par écran (`Features/<Feature>/` avec sa vue et son
  view model), pas de Combine. Le projet Xcode est **généré** (XcodeGen) et non versionné : la source
  de vérité est `ios-app/project.yml` et les `.xcconfig`. Les chemins d'images se résolvent contre
  l'origine de l'URL de l'API, puisque le front sert `/card-images` là où il relaie `/api/v1`.
  Deux **widgets d'écran d'accueil** (extension `ArcaneExchangeWidgets/`) reprennent les tuiles de
  l'accueil web : ils appellent l'API eux-mêmes, avec la session Clerk de l'app lue dans un groupe
  Keychain partagé, et gardent leur dernier instantané dans un App Group.
  Tout ce qui n'est pas un écran (modèles, view models, réseau, config, vues des widgets) vit dans un
  framework partagé `ArcaneExchangeCore`, lié par l'app, l'extension et les tests, qui tournent sans app hôte
  (ADR-0021). Il n'existe qu'une cible de tests, `ArcaneExchangeCoreTests`.

## Outillage et déploiement

- **mise** est l'unique point d'entrée des commandes locales (toolchains + tâches). Rien ne s'exécute
  directement avec `cargo` / `pnpm` / `xcodebuild` dans le flux normal.
- **CI GitHub Actions** : trois pipelines indépendants (backend, frontend, iOS), plus la publication
  d'images. Les tâches iOS sont volontairement hors des tâches globales, pour ne pas déclencher
  l'outillage Xcode à chaque commit.
- **Déploiement** : deux images Docker (`arcane-exchange-backend` distroless, construite depuis
  `backend/` ; `arcane-exchange-frontend` Node/Nitro, depuis `frontend/`) orchestrées par
  `docker-compose.yml` avec Postgres. Sentry est branché côté backend et côté frontend. Le volume
  `card-images` est monté en écriture sur le backend et en lecture seule sur le frontend. Nitro
  sert les images en `immutable` sur un an pour que Cloudflare les mette en cache ; l'URL exposée
  aux clients est donc versionnée par l'origine du fichier, ce qui suppose que la clé de cache Cloudflare inclue la query string (niveau de cache « Standard »,
  par défaut). Une image absente répond 404 sans cache.
