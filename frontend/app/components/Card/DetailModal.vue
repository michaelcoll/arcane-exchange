<script setup lang="ts">
import type { CardOffer } from '~/bindings/CardOffer';
import type { CollectionCard } from '~/bindings/CollectionCard';
import type { CollectionEntryDetail } from '~/bindings/CollectionEntryDetail';
import type { PriceHistoryEntry } from '~/bindings/PriceHistoryEntry';
import type { RarityCode } from '~/bindings/RarityCode';
import { NO_BINDER_LABEL } from '~/utils/card-criteria-url';
import { PURCHASE_SPREAD_TEXT_CLASS } from '~/utils/purchase-spread';
import { RARITY_COLOR_CLASS } from '~/utils/rarity';

const NEUTRAL_ICON_COLOR_CLASS = 'text-[var(--ink-2)]';

/** A collection or search card, or a card of a Trade, which has no rarity: the set icon then
 * stays neutral. The "in my collection" block follows the copies read for the impression. */
type DetailCard = Omit<CollectionCard, 'rarity_code' | 'collection_entry' | 'reserved'> &
  Partial<Pick<CollectionCard, 'rarity_code'>>;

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

// The API orders by price; the reserved offers go last, the price order kept in each group.
const sortedOffers = computed(() => [
  ...cardOffers.value.filter((o) => !o.reserved),
  ...cardOffers.value.filter((o) => o.reserved),
]);
const hasReservedOffer = computed(() => cardOffers.value.some((o) => o.reserved));

const copies = ref<CollectionEntryDetail[]>([]);
// The latest trend of the finish the card is not shown in; `null` until read, or when it could not be.
const otherFinishTrend = ref<number | null>(null);

// Apart from the price history and the offers: their failure must not hide the rest.
const loadCopies = async (card: DetailCard) => {
  copies.value = [];
  otherFinishTrend.value = null;
  try {
    const { entries } = await getImpressionEntries(card.set_code, card.collector_number);
    if (props.card !== card) return;
    copies.value = entries;
    if (entries.some((c) => c.foil !== card.foil)) void loadOtherFinishTrend(card);
  } catch (e) {
    if (props.card !== card) return;
    showError('Impossible de charger les binders', readApiError(e).message);
  }
};

// Failure ignored on purpose: the rows of that finish then show no trend and no spread. The API gives
// a trend of 0 when it is unknown: that is no trend either, never a 0 €.
const loadOtherFinishTrend = async (card: DetailCard) => {
  try {
    const history = await getCardPriceHistory(card.set_code, card.collector_number, {
      foil: !card.foil,
      ...periodDateRange('30 j'),
    });
    if (props.card !== card) return;
    otherFinishTrend.value = history.at(-1)?.trend || null;
  } catch {
    // The rows of that finish keep no trend: nothing else on the screen depends on this read.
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
          page_size: 20,
        }),
        // Ignored on purpose: the set name only decorates the header, and the set code already
        // shown stands in for it.
        getSet(card.set_code).catch(() => null),
      ]);
      if (props.card !== card) return;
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
      if (props.card === card) {
        cardHistoryPending.value = false;
        cardOffersPending.value = false;
      }
    }
  },
  { immediate: true },
);

const cardVariation = computed(() => priceTrend(cardHistoryData.value).variation);

// A neutral spread is darker than in the cell: the modal has no tag background to lift it.
const SPREAD_COLOR_CLASS = {
  ...PURCHASE_SPREAD_TEXT_CLASS,
  par: 'text-slate-500 dark:text-slate-400',
};

// One row per copy; every amount is for one copy, whatever the quantity of the row.
const rows = computed(() =>
  copies.value.map((copy) => {
    const trend =
      copy.foil === props.card.foil
        ? (props.card.price_guide?.trend ?? null)
        : otherFinishTrend.value;
    return { copy, trend, spread: computePurchaseSpread(copy.purchase_price, trend) };
  }),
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
              <CardFoilTag v-if="card.foil" class="ml-2" />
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
            v-if="copies.length > 0"
            class="rounded-xl border border-slate-300 bg-black/5 px-3.5 py-3 dark:border-white/10 dark:bg-zinc-900/60"
          >
            <span
              class="text-2xs font-mono font-medium tracking-widest whitespace-nowrap text-slate-400 uppercase dark:text-slate-500"
              >Dans ma collection</span
            >
            <ul class="mt-2 flex flex-col gap-2.5 text-sm">
              <li
                v-for="{ copy, trend, spread } in rows"
                :key="copy.id"
                data-testid="binder-entry"
                class="flex items-center gap-3"
              >
                <span
                  class="border-primary/35 bg-primary/15 text-primary inline-grid min-w-12 flex-none place-items-center rounded-lg border px-2 py-1 font-mono text-xs font-bold whitespace-nowrap"
                  >×{{ copy.quantity }}</span
                >
                <span class="flex min-w-0 flex-1 flex-col gap-1">
                  <span class="flex min-w-0 items-center gap-1.5">
                    <Icon
                      name="lucide:folder"
                      :size="13"
                      class="shrink-0 text-slate-500 dark:text-slate-400"
                    />
                    <span class="truncate font-semibold">{{
                      copy.binder?.name ?? NO_BINDER_LABEL
                    }}</span>
                  </span>
                  <span
                    class="flex flex-wrap items-center gap-x-1.5 gap-y-1 text-xs text-slate-500 dark:text-slate-400"
                  >
                    <CardFoilTag v-if="copy.foil" />
                    <CardLanguageTag :code="copy.language_code" />
                    <span v-if="copy.purchase_price != null" class="font-mono whitespace-nowrap"
                      >payé {{ formatPrice(copy.purchase_price) }}</span
                    >
                  </span>
                </span>
                <span class="flex flex-none flex-col items-end gap-0.5 font-mono">
                  <span v-if="trend != null" class="font-semibold" data-testid="entry-trend">{{
                    formatPrice(trend)
                  }}</span>
                  <span
                    v-if="spread"
                    :class="['text-xs', SPREAD_COLOR_CLASS[spread.kind]]"
                    data-testid="entry-spread"
                    >{{ spread.deltaCents >= 0 ? '+' : '−'
                    }}{{ formatPrice(Math.abs(spread.deltaCents)) }}</span
                  >
                </span>
              </li>
            </ul>
          </div>

          <div
            v-if="!cardOffersPending && cardOffers.length > 0"
            data-testid="card-offers"
            class="mt-auto rounded-xl border border-slate-300 bg-black/5 px-3.5 py-3 dark:border-white/10 dark:bg-zinc-900/60"
          >
            <span
              class="text-2xs font-mono font-medium tracking-widest whitespace-nowrap text-slate-400 uppercase dark:text-slate-500"
              >{{ cardOffersTotal }} offre{{ cardOffersTotal > 1 ? 's' : '' }}</span
            >
            <ul class="mt-2 flex flex-col gap-2.5 text-sm">
              <li
                v-for="offer in sortedOffers"
                :key="offerKey(offer)"
                data-testid="card-offer"
                class="flex items-center gap-3 max-[720px]:gap-2"
              >
                <span
                  :class="[
                    'flex min-w-0 flex-1 items-center gap-3 max-[720px]:gap-2',
                    offer.reserved && 'opacity-50',
                  ]"
                >
                  <PlayerAvatar :username="offer.owner_username" />
                  <span class="flex min-w-0 flex-1 flex-col gap-1">
                    <span class="truncate font-semibold text-slate-800 dark:text-slate-100">{{
                      offer.owner_username
                    }}</span>
                    <span
                      class="flex items-center gap-x-1.5 text-xs whitespace-nowrap max-[720px]:gap-x-1"
                    >
                      <CardFoilTag v-if="offer.foil" />
                      <CardLanguageTag :code="offer.language_code" />
                      <span class="font-mono text-slate-500 dark:text-slate-400"
                        >×{{ offer.quantity }}</span
                      >
                    </span>
                  </span>
                  <span
                    v-if="offer.selling_price != null"
                    class="text-primary flex-none font-mono text-base font-bold tracking-tight"
                    >{{ formatPrice(offer.selling_price) }}</span
                  >
                </span>
                <span
                  v-if="offer.reserved"
                  title="Réservée"
                  class="text-secondary inline-flex flex-none items-center"
                >
                  <Icon name="lucide:lock" size="15" aria-hidden="true" />
                  <span class="sr-only">Réservée</span>
                </span>
                <button
                  v-else
                  class="bg-primary hover:bg-primary-soft inline-flex flex-none items-center justify-center gap-2 rounded-lg border border-transparent px-3 py-1.5 text-xs leading-none font-bold whitespace-nowrap text-[var(--on-primary)] shadow-lg transition-all duration-150 hover:-translate-y-px active:translate-y-0 disabled:pointer-events-none disabled:opacity-60"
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
              </li>
            </ul>
            <p v-if="hasReservedOffer" class="mt-2.5 text-xs text-slate-400 dark:text-slate-500">
              Une offre réservée est engagée dans un échange déjà accepté : elle ne peut pas être
              demandée pour l'instant.
            </p>
          </div>
        </div>
      </div>
    </div>
  </div>
</template>
