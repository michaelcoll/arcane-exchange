import type { Binders } from '~/bindings/Binders';
import type { CardEntries } from '~/bindings/CardEntries';
import type { CardImport } from '~/bindings/CardImport';
import type { CardImportStarted } from '~/bindings/CardImportStarted';
import type { CollectionParams } from '~/bindings/CollectionParams';
import type { CollectionStats } from '~/bindings/CollectionStats';
import type { PaginatedCollection } from '~/bindings/PaginatedCollection';
import type { PriceHistoryEntry } from '~/bindings/PriceHistoryEntry';
import type { PriceHistoryParams } from '~/bindings/PriceHistoryParams';

export const useCollectionService = () => {
  const { apiCall } = useApi();

  /** One page of the collection: the page adapter of its card list (see `useCardList`). */
  const getCollection = (params: CollectionParams) =>
    apiCall<PaginatedCollection>('/collection', { query: params });

  const importCards = (csv: string) =>
    apiCall<CardImportStarted>('/collection/import', {
      method: 'POST',
      body: csv,
      headers: { 'Content-Type': 'text/plain' },
    });

  /** The whole collection as a ManaBox CSV (`text/csv`, so read as text). */
  const exportCollection = () => apiCall<string>('/collection/export');

  const getCardImport = (id: string) => apiCall<CardImport>(`/collection/import/${id}`);

  const listCardImports = () => apiCall<CardImport[]>('/collection/import');

  const getCollectionStats = () => apiCall<CollectionStats>('/collection/stats');

  /** The player's binders, empty ones included. */
  const getBinders = () => apiCall<Binders>('/collection/binders');

  /** The copies of a card in both finishes, one entry per finish and binder. */
  const getCardEntries = (setCode: string, collectorNumber: string, languageCode: string) =>
    apiCall<CardEntries>(
      `/collection/cards/${encodeURIComponent(setCode)}/${encodeURIComponent(collectorNumber)}/${encodeURIComponent(languageCode)}/entries`,
    );

  const getPriceHistory = (params: PriceHistoryParams) =>
    apiCall<PriceHistoryEntry[]>('/collection/price-history', { query: params });

  return {
    getCollection,
    importCards,
    exportCollection,
    getCardImport,
    listCardImports,
    getCollectionStats,
    getBinders,
    getCardEntries,
    getPriceHistory,
  };
};
