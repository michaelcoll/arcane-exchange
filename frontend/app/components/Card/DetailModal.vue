<script setup lang="ts">
import type { CardOffer } from '~/bindings/CardOffer';
import type { CollectionCard } from '~/bindings/CollectionCard';
import type { CollectionEntryDetail } from '~/bindings/CollectionEntryDetail';
import type { PriceHistoryEntry } from '~/bindings/PriceHistoryEntry';
import type { RarityCode } from '~/bindings/RarityCode';
import { NO_BINDER_LABEL } from '~/utils/card-criteria-url';
import { RARITY_COLOR_CLASS } from '~/utils/rarity';

const NEUTRAL_ICON_COLOR_CLASS = 'text-[var(--ink-2)]';

/** A collection or search card, or a card of a Trade, which has no rarity and no collection
 * entry: the set icon then stays neutral. The "in my collection" block follows the copies read
 * for the impression. */
type DetailCard = Omit<CollectionCard, 'rarity_code' | 'collection_entry' | 'reserved'> &
  Partial<Pick<CollectionCard, 'rarity_code' | 'collection_entry'>>;

const props = defineProps<{
  card: DetailCard;
}>();

const { getSet } = useSetsService();

const setName = ref(props.card.set_code.toUpperCase());
const isSetKnown = ref(false);
const setIconColorClass = computed(() =>
  isSetKnown.value
    ? (RARITY_COLOR_CLASS[props.card.rarity_code as RarityCode] ?? NEUTRAL_ICON_COLOR_CLASS)
    : NEUTRAL_ICON_COLOR_CLASS,
);

const emit = defineEmits<{
  close: [];
}>();

const { getCardPriceHistory, getCardOffers } = useCardsService();
const { getImpressionEntries } = useCollectionService();
const { createTrade, addCard } = useTradeService();
const { showError } = useToast();

const offerKey = (offer: CardOffer) =>
  `${offer.owner_username}-${offer.language_code}-${offer.foil}`;

const startingWith = ref<string | null>(null);

const startTrade = async (offer: CardOffer) => {
  startingWith.value = offerKey(offer);
  try {
    const { id } = await createTrade(offer.owner_username);
    await addCard(id, {
      set_code: props.card.set_code,
      collector_number: props.card.collector_number,
      language_code: offer.language_code,
      foil: offer.foil,
      owner_username: offer.owner_username,
    });
    await navigateTo(`/trade/${id}`);
  } catch (e) {
    showError('Échange impossible', readApiError(e).message);
  } finally {
    startingWith.value = null;
  }
};

const cardHistoryData = ref<PriceHistoryEntry[]>([]);
const cardHistoryPending = ref(false);

const cardOffers = ref<CardOffer[]>([]);
const cardOffersTotal = ref(0);
const cardOffersPending = ref(false);

const copies = ref<CollectionEntryDetail[]>([]);
// Whether the copies are still being read, were read, or could not be: the list item stands in for
// them only while pending or after a failure, never after a read that found none.
const copiesRead = ref<'pending' | 'read' | 'failed'>('pending');

// Apart from the price history and the offers: their failure must not hide the rest.
const loadCopies = async (card: DetailCard) => {
  copies.value = [];
  copiesRead.value = 'pending';
  try {
    const { entries } = await getImpressionEntries(card.set_code, card.collector_number);
    if (props.card !== card) return;
    copies.value = entries;
    copiesRead.value = 'read';
  } catch (e) {
    if (props.card !== card) return;
    copiesRead.value = 'failed';
    showError('Impossible de charger les binders', readApiError(e).message);
  }
};

watch(
  () => props.card,
  async (card) => {
    void loadCopies(card);
    cardHistoryData.value = [];
    cardOffers.value = [];
    cardOffersTotal.value = 0;
    cardHistoryPending.value = true;
    cardOffersPending.value = true;
    setName.value = card.set_code.toUpperCase();
    isSetKnown.value = false;
    try {
      const [history, offers, set] = await Promise.all([
        getCardPriceHistory(card.set_code, card.collector_number, {
          foil: card.foil,
          ...periodDateRange('30 j'),
        }),
        getCardOffers({
          set_code: card.set_code,
          collector_number: card.collector_number,
          sort_by: 'selling_price',
          page: 0,
          page_size: 6,
        }),
        // Ignored on purpose: the set name only decorates the header, and the set code already
        // shown stands in for it.
        getSet(card.set_code).catch(() => null),
      ]);
      cardHistoryData.value = history;
      cardOffers.value = offers.items;
      cardOffersTotal.value = offers.total;
      if (set) {
        setName.value = set.name;
        isSetKnown.value = true;
      }
    } catch (e) {
      // The card changed during the request: the failure is about a card no longer on screen.
      if (props.card !== card) return;
      // The price history and the offers stay empty: the toast says they failed to load.
      showError('Impossible de charger les prix et les offres', readApiError(e).message);
    } finally {
      cardHistoryPending.value = false;
      cardOffersPending.value = false;
    }
  },
  { immediate: true },
);

const cardVariation = computed(() => priceTrend(cardHistoryData.value).variation);

// The summary covers every copy of the finish, whatever binder the list the card comes from is
// filtered on, in every language; the list item stands in while the copies load, or when they
// could not. A player who only has the other finish gets no figures.
const listItemStandsIn = computed(() => copiesRead.value !== 'read');
const owned = computed(() => {
  const sameFinish = copies.value.filter((c) => c.foil === props.card.foil);
  if (sameFinish.length === 0) {
    return copies.value.length === 0 && listItemStandsIn.value ? props.card.collection_entry : null;
  }
  const quantity = sameFinish.reduce((sum, c) => sum + c.quantity, 0);
  const priced = sameFinish.filter((c) => c.purchase_price != null);
  const pricedQuantity = priced.reduce((sum, c) => sum + c.quantity, 0);
  const paid = priced.reduce((sum, c) => sum + c.purchase_price! * c.quantity, 0);
  return {
    quantity,
    purchase_price: pricedQuantity > 0 ? Math.floor(paid / pricedQuantity) : null,
  };
});
const ownedSpread = computed(() =>
  computePurchaseSpread(owned.value?.purchase_price, props.card.price_guide?.trend),
);

const onKeydown = (e: KeyboardEvent) => {
  if (e.key === 'Escape') emit('close');
};

onMounted(() => window.addEventListener('keydown', onKeydown));
onUnmounted(() => window.removeEventListener('keydown', onKeydown));
</script>

<template>
  <div
    class="fixed inset-0 z-[80] grid animate-[fade_0.2s_ease] place-items-center bg-black/60 px-5 pt-[calc(1.25rem+env(safe-area-inset-top))] pb-5 backdrop-blur-sm"
    @click="emit('close')"
  >
    <div
      class="relative max-h-[calc(100dvh-40px-env(safe-area-inset-top))] w-full max-w-[840px] animate-[pop_0.26s_cubic-bezier(0.3,1.2,0.4,1)] overflow-hidden rounded-3xl border border-slate-300 p-0 shadow-2xl max-[720px]:max-w-[440px] dark:border-white/15"
      @click.stop
    >
      <button
        class="absolute top-3.5 right-3.5 z-[5] grid h-9 w-9 place-items-center rounded-lg border border-slate-200 bg-slate-100 text-slate-600 transition-all duration-150 hover:border-slate-300 hover:bg-slate-50 hover:text-slate-800 dark:border-white/10 dark:bg-white/5 dark:text-slate-300 dark:hover:border-white/15 dark:hover:bg-zinc-800 dark:hover:text-slate-100"
        @click="emit('close')"
      >
        <Icon name="lucide:x" :size="16" />
      </button>

      <div
        class="grid max-h-[calc(100dvh-40px-env(safe-area-inset-top))] [grid-template-columns:minmax(300px,360px)_1fr] overflow-y-auto max-[720px]:[grid-template-columns:1fr]"
      >
        <div
          class="relative flex items-center justify-center border-r border-slate-200/60 bg-white/40 p-7 backdrop-blur-md max-[720px]:border-r-0 max-[720px]:border-b max-[720px]:p-6 dark:border-white/10 dark:bg-zinc-900/40"
        >
          <MtgCard
            :image-url="card.image_url"
            :image-back-url="card.image_back_url"
            flippable
            :name="card.name"
            class="w-full max-w-[300px] drop-shadow-2xl max-[720px]:max-w-[260px]"
          />
        </div>

        <div class="flex min-w-0 flex-col gap-4 bg-white px-6 py-7 dark:bg-zinc-800">
          <div>
            <h3 class="font-display mb-1.5 text-xl font-semibold tracking-tight">
              {{ card.name }}
            </h3>
            <span
              class="flex min-w-0 items-center gap-2 text-sm whitespace-nowrap text-slate-400 dark:text-slate-500"
            >
              <i
                class="ss shrink-0"
                :class="[`ss-${card.set_code.toLowerCase()}`, setIconColorClass]"
                aria-hidden="true"
              />
              <span class="min-w-0 truncate">{{ setName }}</span>
              <span class="font-mono text-slate-300 dark:text-slate-600" aria-hidden="true">·</span>
              <span class="font-mono text-slate-800 dark:text-slate-100"
                >#{{ card.collector_number }}</span
              >
              <CardFoilBadge v-if="card.foil" class="ml-2" />
            </span>
          </div>

          <div
            class="rounded-xl border border-slate-300 bg-black/5 px-3.5 py-3 dark:border-white/10 dark:bg-zinc-900/60"
          >
            <div class="flex items-center justify-between">
              <span
                class="text-2xs font-mono font-medium tracking-widest whitespace-nowrap text-slate-400 uppercase dark:text-slate-500"
                >Marché · CardMarket · 30 j</span
              >
              <span
                data-testid="card-variation"
                :class="[
                  'font-mono text-xs',
                  cardVariation.positive ? 'text-primary' : 'text-red-500 dark:text-red-400',
                ]"
              >
                {{ cardVariation.positive ? '▴' : '▾' }}
                {{ cardVariation.pctLabel }}
              </span>
            </div>
            <div class="mt-2 flex items-center gap-2.5">
              <span data-testid="card-trend-price" class="font-mono text-xl font-bold">{{
                formatPrice(card.price_guide?.trend ?? 0)
              }}</span>
            </div>
            <div class="mt-2 h-[140px]">
              <PriceTrendGraph :entries="cardHistoryData" :pending="cardHistoryPending" detail />
            </div>
          </div>

          <div
            v-if="(listItemStandsIn && card.collection_entry) || copies.length > 0"
            class="rounded-xl border border-slate-300 bg-black/5 px-3.5 py-3 dark:border-white/10 dark:bg-zinc-900/60"
          >
            <span
              class="text-2xs font-mono font-medium tracking-widest whitespace-nowrap text-slate-400 uppercase dark:text-slate-500"
              >Dans ma collection</span
            >
            <dl v-if="owned" class="mt-2 flex flex-col gap-1.5 text-sm">
              <div class="flex items-center justify-between gap-3">
                <dt class="text-slate-500 dark:text-slate-400">Exemplaires</dt>
                <dd class="font-mono font-semibold">×{{ owned.quantity }}</dd>
              </div>
              <div
                v-if="owned.purchase_price != null"
                class="flex items-center justify-between gap-3"
              >
                <dt class="text-slate-500 dark:text-slate-400">Prix d'achat</dt>
                <dd class="font-mono font-semibold" data-testid="purchase-price">
                  {{ formatPrice(owned.purchase_price) }}
                </dd>
              </div>
              <div v-if="ownedSpread" class="flex items-center justify-between gap-3">
                <dt class="text-slate-500 dark:text-slate-400">Écart depuis l'achat</dt>
                <dd
                  :class="[
                    'font-mono font-semibold',
                    ownedSpread.kind === 'loss' ? 'text-red-500 dark:text-red-400' : 'text-primary',
                  ]"
                >
                  {{ ownedSpread.deltaCents >= 0 ? '+' : '−'
                  }}{{ formatPrice(Math.abs(ownedSpread.deltaCents)) }} · {{ ownedSpread.abs }} %
                </dd>
              </div>
            </dl>
            <ul v-if="copies.length > 0" class="mt-3 flex flex-col gap-1.5 text-sm">
              <li
                v-for="copy in copies"
                :key="copy.id"
                data-testid="binder-entry"
                class="flex items-center justify-between gap-3"
              >
                <span class="flex min-w-0 items-center gap-2">
                  <Icon
                    name="lucide:folder"
                    :size="14"
                    class="flex-none text-slate-400 dark:text-slate-500"
                  />
                  <span class="min-w-0 truncate text-slate-500 dark:text-slate-400">{{
                    copy.binder?.name ?? NO_BINDER_LABEL
                  }}</span>
                  <span class="font-mono text-slate-400 dark:text-slate-500">{{
                    copy.language_code.toUpperCase()
                  }}</span>
                  <CardFoilBadge v-if="copy.foil" />
                </span>
                <span class="font-mono font-semibold">×{{ copy.quantity }}</span>
              </li>
            </ul>
          </div>

          <div class="mt-auto flex flex-col gap-2.5">
            <span class="text-sm text-slate-400 dark:text-slate-500">
              <template v-if="cardOffersPending">Chargement…</template>
              <template v-else-if="cardOffersTotal > 0">
                <b class="font-semibold text-slate-800 dark:text-slate-100"
                  >{{ cardOffersTotal }} offre{{ cardOffersTotal > 1 ? 's' : '' }}</b
                >
                pour cette carte
              </template>
              <template v-else>Personne d'autre ne propose cette carte pour l'instant.</template>
            </span>

            <div
              v-if="cardOffers.length > 0"
              class="grid grid-cols-2 gap-2 max-[720px]:grid-cols-1"
            >
              <div
                v-for="offer in cardOffers"
                :key="offerKey(offer)"
                data-testid="card-offer"
                class="relative flex flex-col gap-2.5 rounded-xl border border-slate-200 bg-white px-3.5 py-3 dark:border-white/10 dark:bg-zinc-900"
              >
                <div class="flex items-center gap-2.5">
                  <PlayerAvatar :username="offer.owner_username" />
                  <div class="min-w-0 flex-1">
                    <div
                      class="overflow-hidden text-sm font-semibold text-ellipsis whitespace-nowrap text-slate-800 dark:text-slate-100"
                    >
                      {{ offer.owner_username }}
                    </div>
                    <span
                      class="flex items-center gap-1.5 text-xs text-slate-400 dark:text-slate-500"
                    >
                      <span class="font-mono">{{ offer.language_code.toUpperCase() }}</span>
                      <CardFoilBadge v-if="offer.foil" />
                      <span
                        ><span class="font-mono">×{{ offer.quantity }}</span> dispo</span
                      >
                    </span>
                  </div>
                </div>
                <div class="flex items-center justify-between">
                  <span class="font-mono text-base font-bold tracking-tight">{{
                    formatPrice(offer.selling_price ?? 0)
                  }}</span>
                  <span
                    v-if="offer.reserved"
                    class="text-2xs border-secondary/40 bg-secondary/10 text-secondary inline-flex items-center gap-1 rounded-lg border px-3 py-1.5 font-mono font-bold whitespace-nowrap"
                  >
                    <Icon name="lucide:lock" size="12" />
                    Réservée
                  </span>
                  <button
                    v-else
                    class="bg-primary hover:bg-primary-soft inline-flex items-center justify-center gap-2 rounded-lg border border-transparent px-3 py-1.5 text-xs leading-none font-bold whitespace-nowrap text-[var(--on-primary)] shadow-lg transition-all duration-150 hover:-translate-y-px active:translate-y-0 disabled:pointer-events-none disabled:opacity-60"
                    :disabled="startingWith !== null"
                    @click="startTrade(offer)"
                  >
                    <Icon
                      v-if="startingWith === offerKey(offer)"
                      name="lucide:loader-circle"
                      size="13"
                      class="animate-spin"
                    />
                    <template v-else>Échanger</template>
                  </button>
                </div>
              </div>
            </div>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>
