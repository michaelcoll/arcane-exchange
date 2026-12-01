import type { CardOffersParams } from '~/bindings/CardOffersParams';
import type { CardPriceHistoryParams } from '~/bindings/CardPriceHistoryParams';
import type { PaginatedCardOffers } from '~/bindings/PaginatedCardOffers';
import type { PriceHistoryEntry } from '~/bindings/PriceHistoryEntry';

export const useCardsService = () => {
  const { apiCall } = useApi();

  // Keyed by impression (set and collector number), whatever the language. `foil` is required:
  // the catalog doesn't know a card's finish, so the caller must always say which price series
  // it wants.
  const getCardPriceHistory = (
    setCode: string,
    collectorNumber: string,
    params: CardPriceHistoryParams,
  ) =>
    apiCall<PriceHistoryEntry[]>(
      `/card/${encodeURIComponent(setCode)}/${encodeURIComponent(collectorNumber)}/price-history`,
      { query: params },
    );

  const getCardOffers = (params: CardOffersParams) =>
    apiCall<PaginatedCardOffers>('/card/offers', { query: params });

  return {
    getCardPriceHistory,
    getCardOffers,
  };
};
