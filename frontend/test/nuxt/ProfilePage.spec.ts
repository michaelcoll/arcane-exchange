import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import { clearNuxtData } from '#app';
import { mockNuxtImport, mountSuspended } from '@nuxt/test-utils/runtime';
import { flushPromises } from '@vue/test-utils';
import type { VueWrapper } from '@vue/test-utils';
import { ref } from 'vue';
import type { Ref } from 'vue';
import ProfilePage from '~/pages/profile/index.vue';

// `useAuth` is also called by the auth middleware, app.vue and the register-user plugin, so the
// mocked state must hold refs from the start (as in `TradePage.spec`).
const { authState } = await vi.hoisted(async () => {
  const { ref } = await import('vue');
  return {
    authState: {
      isLoaded: ref(true) as Ref<boolean>,
      isSignedIn: ref<boolean | undefined>(true),
      getToken: ref(vi.fn().mockResolvedValue('token')),
    },
  };
});

const { collectionService, tradeSettingsService } = vi.hoisted(() => ({
  collectionService: {
    getCollectionStats: vi.fn(),
    getBinders: vi.fn(),
    importCards: vi.fn(),
    exportCollection: vi.fn(),
    getCardImport: vi.fn(),
    listCardImports: vi.fn(),
  },
  tradeSettingsService: {
    getVisibility: vi.fn(),
    setVisibility: vi.fn(),
    getTradeBinders: vi.fn(),
    addTradeBinder: vi.fn(),
    removeTradeBinder: vi.fn(),
    getRarityFilters: vi.fn(),
    setRarityFilter: vi.fn(),
  },
}));

mockNuxtImport('useAuth', () => () => authState);
mockNuxtImport('useCollectionService', () => () => collectionService);
mockNuxtImport('useTradeSettingsService', () => () => tradeSettingsService);
// The register-user plugin calls it while the Nuxt test app boots, with no backend to answer.
mockNuxtImport('useUserService', () => () => ({ register: () => Promise.resolve() }));
mockNuxtImport('useUser', () => () => ({
  user: ref({ fullName: 'Jace Beleren', username: 'jace', imageUrl: null }),
}));

const stats = (totalCards: number) => ({
  total_cards: totalCards,
  unique_cards: totalCards,
  price_trend_min: null,
  price_trend_max: null,
  binders: [],
});

const importStatus = (status: string) => ({
  id: 'imp-1',
  status,
  source_lines: 3,
  total_lines: 3,
  processed_lines: 3,
  errors: [],
  error_count: 0,
  error_message: null,
  error_code: status === 'failed' ? 'internal' : null,
  created_at: '2026-01-01T00:00:00Z',
  finished_at: '2026-01-01T00:00:01Z',
});

const mountProfile = async (visibility: 'trade' | 'private' = 'private') => {
  tradeSettingsService.getVisibility.mockResolvedValue({ visibility });
  const wrapper = await mountSuspended(ProfilePage, { route: '/profile' });
  await flushPromises();
  return wrapper;
};

const clickButton = async (wrapper: VueWrapper, text: string) => {
  const button = wrapper.findAll('button').find((b) => b.text().includes(text));
  expect(button, `button "${text}"`).toBeDefined();
  await button!.trigger('click');
  await flushPromises();
};

const chooseCsv = async (wrapper: VueWrapper) => {
  const input = wrapper.find('input[type="file"]');
  const file = new File(['name,quantity'], 'collection.csv', { type: 'text/csv' });
  Object.defineProperty(input.element, 'files', { value: [file], configurable: true });
  await input.trigger('change');
  await flushPromises();
};

describe('Profile page: import a ManaBox collection', () => {
  beforeEach(() => {
    vi.clearAllMocks();
    clearNuxtData();
    collectionService.getCollectionStats.mockResolvedValue(stats(12));
    collectionService.getBinders.mockResolvedValue({ binders: [] });
    collectionService.importCards.mockResolvedValue({ id: 'imp-1' });
    collectionService.getCardImport.mockResolvedValue(importStatus('completed'));
    collectionService.listCardImports.mockResolvedValue([]);
    tradeSettingsService.getTradeBinders.mockResolvedValue({ binders: [] });
    tradeSettingsService.getRarityFilters.mockResolvedValue({ rarities: [] });
  });

  it('opens the import modal from the "Ma collection" section', async () => {
    const wrapper = await mountProfile();
    expect(wrapper.text()).toContain('Ma collection');
    expect(wrapper.text()).not.toContain('Glisse ton fichier .csv ici');

    await clickButton(wrapper, 'Importer depuis ManaBox');

    expect(wrapper.text()).toContain('Glisse ton fichier .csv ici');
  });

  it('asks for confirmation before sending anything when the player has cards', async () => {
    const wrapper = await mountProfile();
    await clickButton(wrapper, 'Importer depuis ManaBox');

    await chooseCsv(wrapper);

    expect(wrapper.text()).toContain('entièrement remplacée');
    expect(collectionService.importCards).not.toHaveBeenCalled();

    await clickButton(wrapper, 'Tout remplacer');
    expect(collectionService.importCards).toHaveBeenCalledWith('name,quantity');
  });

  it('asks for confirmation when the stats failed to load', async () => {
    collectionService.getCollectionStats.mockRejectedValue(new Error('boom'));
    const wrapper = await mountProfile();
    await clickButton(wrapper, 'Importer depuis ManaBox');

    await chooseCsv(wrapper);

    expect(wrapper.text()).toContain('entièrement remplacée');
    expect(collectionService.importCards).not.toHaveBeenCalled();
  });

  it('imports without confirmation when the collection is empty', async () => {
    collectionService.getCollectionStats.mockResolvedValue(stats(0));
    const wrapper = await mountProfile();
    await clickButton(wrapper, 'Importer depuis ManaBox');

    await chooseCsv(wrapper);

    expect(wrapper.text()).not.toContain('entièrement remplacée');
    expect(collectionService.importCards).toHaveBeenCalledWith('name,quantity');
  });

  it('asks for confirmation on a second import right after a successful one', async () => {
    // The page load, then the read at the opening of the modal.
    collectionService.getCollectionStats.mockResolvedValueOnce(stats(0));
    collectionService.getCollectionStats.mockResolvedValueOnce(stats(0));
    collectionService.getCollectionStats.mockResolvedValue(stats(3));
    const wrapper = await mountProfile();
    await clickButton(wrapper, 'Importer depuis ManaBox');
    await chooseCsv(wrapper);
    await clickButton(wrapper, 'Fermer');
    collectionService.importCards.mockClear();

    await clickButton(wrapper, 'Importer depuis ManaBox');
    await chooseCsv(wrapper);

    expect(wrapper.text()).toContain('entièrement remplacée');
    expect(collectionService.importCards).not.toHaveBeenCalled();
  });

  it('asks for confirmation when the modal was closed during an import that filled the collection', async () => {
    collectionService.getCollectionStats.mockResolvedValueOnce(stats(0));
    collectionService.getCardImport.mockResolvedValue(importStatus('processing'));
    const wrapper = await mountProfile();
    await clickButton(wrapper, 'Importer depuis ManaBox');
    await chooseCsv(wrapper);
    await wrapper.find('div.fixed').trigger('click');
    await flushPromises();
    expect(wrapper.text()).not.toContain('Glisse ton fichier .csv ici');
    collectionService.getCollectionStats.mockResolvedValue(stats(3));
    collectionService.importCards.mockClear();

    await clickButton(wrapper, 'Importer depuis ManaBox');
    await chooseCsv(wrapper);

    expect(wrapper.text()).toContain('entièrement remplacée');
    expect(collectionService.importCards).not.toHaveBeenCalled();
  });

  it('asks for confirmation when the stats are still being read again', async () => {
    collectionService.getCollectionStats.mockResolvedValueOnce(stats(0));
    const wrapper = await mountProfile();
    collectionService.getCollectionStats.mockReturnValue(new Promise(() => {}));

    await clickButton(wrapper, 'Importer depuis ManaBox');
    await chooseCsv(wrapper);

    expect(wrapper.text()).toContain('entièrement remplacée');
    expect(collectionService.importCards).not.toHaveBeenCalled();
  });

  it('reloads the trade settings after a successful import', async () => {
    const wrapper = await mountProfile('trade');
    expect(collectionService.getBinders).toHaveBeenCalledTimes(1);
    expect(tradeSettingsService.getTradeBinders).toHaveBeenCalledTimes(1);
    expect(tradeSettingsService.getRarityFilters).toHaveBeenCalledTimes(1);
    await clickButton(wrapper, 'Importer depuis ManaBox');
    await chooseCsv(wrapper);
    await clickButton(wrapper, 'Tout remplacer');

    expect(collectionService.getBinders).toHaveBeenCalledTimes(2);
    expect(tradeSettingsService.getTradeBinders).toHaveBeenCalledTimes(2);
    expect(tradeSettingsService.getRarityFilters).toHaveBeenCalledTimes(2);
  });

  it('does not reload the trade settings after a failed import', async () => {
    collectionService.getCardImport.mockResolvedValue(importStatus('failed'));
    const wrapper = await mountProfile('trade');
    await clickButton(wrapper, 'Importer depuis ManaBox');
    await chooseCsv(wrapper);
    await clickButton(wrapper, 'Tout remplacer');

    expect(collectionService.getCardImport).toHaveBeenCalled();
    expect(collectionService.getBinders).toHaveBeenCalledTimes(1);
    expect(tradeSettingsService.getTradeBinders).toHaveBeenCalledTimes(1);
    expect(tradeSettingsService.getRarityFilters).toHaveBeenCalledTimes(1);
  });
});

describe('Profile page: export the collection to ManaBox', () => {
  const downloads: { name: string; href: string }[] = [];
  let blobs: Blob[] = [];

  beforeEach(() => {
    vi.clearAllMocks();
    clearNuxtData();
    downloads.length = 0;
    blobs = [];
    vi.useFakeTimers({ toFake: ['Date'] });
    vi.setSystemTime(new Date(2026, 0, 5, 23, 30));
    URL.createObjectURL = vi.fn((blob: Blob) => {
      blobs.push(blob);
      return 'blob:csv';
    });
    URL.revokeObjectURL = vi.fn();
    vi.spyOn(HTMLAnchorElement.prototype, 'click').mockImplementation(function (
      this: HTMLAnchorElement,
    ) {
      downloads.push({ name: this.download, href: this.href });
    });
    collectionService.getCollectionStats.mockResolvedValue(stats(12));
    collectionService.getBinders.mockResolvedValue({ binders: [] });
    collectionService.exportCollection.mockResolvedValue('Binder Name,Name\r\n');
    tradeSettingsService.getTradeBinders.mockResolvedValue({ binders: [] });
    tradeSettingsService.getRarityFilters.mockResolvedValue({ rarities: [] });
  });

  afterEach(() => {
    vi.useRealTimers();
    vi.restoreAllMocks();
  });

  it('downloads the CSV under a file name dated with the local day', async () => {
    const wrapper = await mountProfile();

    await clickButton(wrapper, 'Exporter vers ManaBox');

    expect(collectionService.exportCollection).toHaveBeenCalledTimes(1);
    expect(downloads).toEqual([
      { name: 'arcane-exchange-collection-2026-01-05.csv', href: 'blob:csv' },
    ]);
    expect(await blobs[0]!.text()).toBe('Binder Name,Name\r\n');
    expect(blobs[0]!.type).toContain('text/csv');
  });

  it('disables the row while the export runs', async () => {
    let finish: (csv: string) => void = () => {};
    collectionService.exportCollection.mockReturnValue(
      new Promise<string>((resolve) => {
        finish = resolve;
      }),
    );
    const wrapper = await mountProfile();

    await clickButton(wrapper, 'Exporter vers ManaBox');
    const row = () => wrapper.findAll('button').find((b) => b.text().includes('Exporter vers'))!;
    expect(row().attributes('disabled')).toBeDefined();
    await row().trigger('click');
    expect(collectionService.exportCollection).toHaveBeenCalledTimes(1);

    finish('Binder Name\r\n');
    await flushPromises();
    expect(row().attributes('disabled')).toBeUndefined();
    expect(downloads).toHaveLength(1);
  });

  it('shows a toast with the translated message when the export fails, and downloads nothing', async () => {
    collectionService.exportCollection.mockRejectedValue({
      data: { code: 'import_already_running' },
    });
    const { toasts } = useToast();
    toasts.value = [];
    const wrapper = await mountProfile();

    await clickButton(wrapper, 'Exporter vers ManaBox');

    expect(toasts.value.map((t) => t.message)).toEqual(['Un import est déjà en cours.']);
    expect(downloads).toEqual([]);
    const row = wrapper.findAll('button').find((b) => b.text().includes('Exporter vers'))!;
    expect(row.attributes('disabled')).toBeUndefined();
  });
});
