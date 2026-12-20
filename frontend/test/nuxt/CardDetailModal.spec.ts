import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import { flushPromises, mount, type VueWrapper } from '@vue/test-utils';
import CardDetailModal from '~/components/Card/DetailModal.vue';
import type { CardOffer } from '~/bindings/CardOffer';
import type { CollectionCard } from '~/bindings/CollectionCard';
import type { CollectionEntryDetail } from '~/bindings/CollectionEntryDetail';
import type { RarityCode } from '~/bindings/RarityCode';
import formatPrice from '~/utils/format-price';

const {
  getCardPriceHistoryMock,
  getCardOffersMock,
  getSetMock,
  createTradeMock,
  addCardMock,
  showErrorMock,
  getImpressionEntriesMock,
} = vi.hoisted(() => ({
  getCardPriceHistoryMock: vi.fn(),
  getCardOffersMock: vi.fn(),
  getSetMock: vi.fn(),
  createTradeMock: vi.fn(),
  addCardMock: vi.fn(),
  showErrorMock: vi.fn(),
  getImpressionEntriesMock: vi.fn(),
}));

vi.mock('~/composables/useCollectionService', () => ({
  useCollectionService: () => ({
    getImpressionEntries: getImpressionEntriesMock,
  }),
}));

vi.mock('~/composables/useCardsService', () => ({
  useCardsService: () => ({
    getCardPriceHistory: getCardPriceHistoryMock,
    getCardOffers: getCardOffersMock,
  }),
}));

vi.mock('~/composables/useSetsService', () => ({
  useSetsService: () => ({
    getSet: getSetMock,
  }),
}));

vi.mock('~/composables/useTradeService', () => ({
  useTradeService: () => ({
    createTrade: createTradeMock,
    addCard: addCardMock,
  }),
}));

vi.mock('~/composables/useToast', () => ({
  useToast: () => ({
    showError: showErrorMock,
  }),
}));

const stubs = {
  MtgCard: true,
  EnvelopeGraph: true,
  PlayerAvatar: true,
  Icon: true,
};

const baseCard: CollectionCard = {
  set_code: 'neo',
  collector_number: '123',
  language_code: 'en',
  foil: false,
  name: 'Test Card',
  rarity_code: 'R',
  scryfall_id: 'scryfall-1',
  image_url: null,
  image_back_url: null,
  collection_entry: null,
  reserved: false,
  price_guide: null,
};

const offer = (overrides: Partial<CardOffer> = {}): CardOffer => ({
  owner_username: 'alice',
  language_code: 'EN',
  foil: false,
  quantity: 1,
  selling_price: 100,
  reserved: false,
  ...overrides,
});

const RARITY_COLOR_CLASS: Record<RarityCode, string> = {
  C: 'text-rarity-common',
  U: 'text-rarity-uncommon',
  R: 'text-rarity-rare',
  M: 'text-rarity-mythic',
  S: 'text-rarity-special',
};

const NEUTRAL_COLOR_CLASS = 'text-[var(--ink-2)]';
const FOIL = '[aria-label="Foil"]';

describe('CardDetailModal', () => {
  let wrapper: VueWrapper | undefined;

  beforeEach(() => {
    getCardPriceHistoryMock.mockReset().mockResolvedValue([]);
    getCardOffersMock.mockReset().mockResolvedValue({ items: [], total: 0 });
    getSetMock.mockReset().mockResolvedValue({ code: 'NEO', name: 'Kamigawa: Neon Dynasty' });
    createTradeMock.mockReset();
    addCardMock.mockReset();
    showErrorMock.mockReset();
    getImpressionEntriesMock.mockReset().mockResolvedValue({ entries: [] });
  });

  afterEach(() => {
    wrapper?.unmount();
    wrapper = undefined;
    vi.useRealTimers();
  });

  it.each([false, true])(
    'asks for the price history of the impression with its finish (foil: %s) over the last 30 days',
    async (foil) => {
      vi.useFakeTimers({ toFake: ['Date'] });
      vi.setSystemTime(new Date(2026, 2, 15));
      wrapper = mount(CardDetailModal, {
        props: { card: { ...baseCard, foil } },
        global: { stubs },
      });
      await flushPromises();
      expect(getCardPriceHistoryMock).toHaveBeenCalledTimes(1);
      expect(getCardPriceHistoryMock).toHaveBeenCalledWith('neo', '123', {
        foil,
        start_date: '2026-02-14',
        end_date: '2026-03-15',
      });
    },
  );

  it('shows a rise with an up arrow and a signed, one-decimal percentage', async () => {
    getCardPriceHistoryMock.mockResolvedValue([
      { date: '2026-03-01', low: 90000, avg: 95000, trend: 100000 },
      { date: '2026-03-15', low: 90000, avg: 95000, trend: 101200 },
    ]);
    wrapper = mount(CardDetailModal, {
      props: { card: baseCard },
      global: { stubs },
    });
    await flushPromises();
    const variation = wrapper.find('[data-testid="card-variation"]');
    expect(variation.text()).toBe('▴ +1,2 %');
    expect(variation.classes()).toContain('text-primary');
  });

  it('shows a drop with a down arrow, a true minus sign and the red tone', async () => {
    getCardPriceHistoryMock.mockResolvedValue([
      { date: '2026-03-01', low: 700, avg: 900, trend: 1000 },
      { date: '2026-03-15', low: 700, avg: 750, trend: 800 },
    ]);
    wrapper = mount(CardDetailModal, {
      props: { card: baseCard },
      global: { stubs },
    });
    await flushPromises();
    const variation = wrapper.find('[data-testid="card-variation"]');
    expect(variation.text()).toBe('▾ −20,0 %');
    expect(variation.classes()).toContain('text-red-500');
  });

  it('keeps the trend price of the price guide above the graph, not the last trend of the history', async () => {
    getCardPriceHistoryMock.mockResolvedValue([
      { date: '2026-03-01', low: 700, avg: 900, trend: 1000 },
      { date: '2026-03-15', low: 700, avg: 750, trend: 800 },
    ]);
    wrapper = mount(CardDetailModal, {
      props: {
        card: { ...baseCard, price_guide: { low: null, avg: null, trend: 4321 } },
      },
      global: { stubs },
    });
    await flushPromises();
    expect(wrapper.find('[data-testid="card-trend-price"]').text()).toBe(formatPrice(4321));
  });

  it('says there is not enough history when the card has fewer than two entries', async () => {
    wrapper = mount(CardDetailModal, {
      props: { card: baseCard },
      global: { stubs },
    });
    await flushPromises();
    expect(wrapper.text()).toContain("Pas encore assez d'historique");
    expect(wrapper.findComponent({ name: 'EnvelopeGraph' }).exists()).toBe(false);
  });

  it('draws the detailed graph once the card has two entries', async () => {
    getCardPriceHistoryMock.mockResolvedValue([
      { date: '2026-03-01', low: 700, avg: 900, trend: 1000 },
      { date: '2026-03-15', low: 700, avg: 750, trend: 800 },
    ]);
    wrapper = mount(CardDetailModal, {
      props: { card: baseCard },
      global: { stubs },
    });
    await flushPromises();
    const graph = wrapper.findComponent({ name: 'EnvelopeGraph' });
    expect(graph.exists()).toBe(true);
    expect(graph.props('detail')).toBe(true);
    expect(wrapper.text()).not.toContain("Pas encore assez d'historique");
  });

  it('emits "close" when clicking the backdrop', async () => {
    wrapper = mount(CardDetailModal, {
      props: { card: baseCard },
      global: { stubs },
    });
    await wrapper.trigger('click');
    expect(wrapper.emitted('close')).toHaveLength(1);
  });

  it('emits "close" when clicking the close button', async () => {
    wrapper = mount(CardDetailModal, {
      props: { card: baseCard },
      global: { stubs },
    });
    await wrapper.find('button').trigger('click');
    expect(wrapper.emitted('close')).toHaveLength(1);
  });

  it('does not emit "close" when clicking inside the panel', async () => {
    wrapper = mount(CardDetailModal, {
      props: { card: baseCard },
      global: { stubs },
    });
    await wrapper.find('h3').trigger('click');
    expect(wrapper.emitted('close')).toBeUndefined();
  });

  it('emits "close" on Escape key while mounted', async () => {
    wrapper = mount(CardDetailModal, {
      props: { card: baseCard },
      global: { stubs },
    });
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }));
    expect(wrapper.emitted('close')).toHaveLength(1);
  });

  it('stops listening for Escape after unmount', async () => {
    wrapper = mount(CardDetailModal, {
      props: { card: baseCard },
      global: { stubs },
    });
    wrapper.unmount();
    expect(() =>
      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' })),
    ).not.toThrow();
  });

  it('displays the full set name once the /sets endpoint resolves', async () => {
    wrapper = mount(CardDetailModal, {
      props: { card: baseCard },
      global: { stubs },
    });
    await flushPromises();
    expect(wrapper.text()).toContain('Kamigawa: Neon Dynasty');
    expect(wrapper.text()).not.toContain('NEO');
  });

  it('falls back to the uppercased set code when the set is unknown to the backend', async () => {
    getSetMock.mockRejectedValue(new Error('404'));
    wrapper = mount(CardDetailModal, {
      props: { card: baseCard },
      global: { stubs },
    });
    await flushPromises();
    expect(wrapper.text()).toContain('NEO');
  });

  it('colors the set icon neutral when the set is unknown to the backend, regardless of rarity', async () => {
    getSetMock.mockRejectedValue(new Error('404'));
    wrapper = mount(CardDetailModal, {
      props: { card: baseCard },
      global: { stubs },
    });
    await flushPromises();
    expect(wrapper.find('i.ss').classes()).toContain(NEUTRAL_COLOR_CLASS);
  });

  it.each(Object.entries(RARITY_COLOR_CLASS) as [RarityCode, string][])(
    'colors the set icon with the token for rarity %s',
    async (rarityCode, colorClass) => {
      wrapper = mount(CardDetailModal, {
        props: { card: { ...baseCard, rarity_code: rarityCode } },
        global: { stubs },
      });
      await flushPromises();
      expect(wrapper.find('i.ss').classes()).toContain(colorClass);
    },
  );

  it('colors the set icon neutral when the rarity code is unknown', async () => {
    wrapper = mount(CardDetailModal, {
      props: { card: { ...baseCard, rarity_code: 'X' as RarityCode } },
      global: { stubs },
    });
    await flushPromises();
    expect(wrapper.find('i.ss').classes()).toContain(NEUTRAL_COLOR_CLASS);
  });

  it('asks for the offers of every language and finish, whatever the language and finish of the card', async () => {
    wrapper = mount(CardDetailModal, {
      props: { card: { ...baseCard, language_code: 'FR', foil: true } },
      global: { stubs },
    });
    await flushPromises();
    expect(getCardOffersMock).toHaveBeenCalledTimes(1);
    expect(getCardOffersMock).toHaveBeenCalledWith({
      set_code: 'neo',
      collector_number: '123',
      sort_by: 'selling_price',
      page: 0,
      page_size: 20,
    });
  });

  const offerRows = () => wrapper!.findAll('[data-testid="card-offer"]');

  it('shows the player, the language, the quantity and the price of each offer, and the foil tag on foil offers only', async () => {
    getCardOffersMock.mockResolvedValue({
      items: [
        offer({ language_code: 'JA', foil: true, quantity: 3, selling_price: 250 }),
        offer({ owner_username: 'bob' }),
      ],
      total: 2,
    });
    wrapper = mount(CardDetailModal, { props: { card: baseCard }, global: { stubs } });
    await flushPromises();
    const rows = offerRows();
    expect(rows).toHaveLength(2);
    expect(rows[0]!.text()).toContain('alice');
    expect(rows[0]!.text()).toContain('JA');
    expect(rows[0]!.text()).toContain('×3');
    expect(rows[0]!.text()).toContain(formatPrice(250));
    expect(rows[0]!.find(FOIL).exists()).toBe(true);
    expect(rows[0]!.text()).not.toContain('Foil');
    expect(rows[1]!.text()).toContain('EN');
    expect(rows[1]!.find(FOIL).exists()).toBe(false);
  });

  it('shows the foil tag in the header for a foil card only', async () => {
    wrapper = mount(CardDetailModal, {
      props: { card: { ...baseCard, foil: true } },
      global: { stubs },
    });
    await flushPromises();
    expect(wrapper.find(FOIL).exists()).toBe(true);
    await wrapper.setProps({ card: { ...baseCard, foil: false, scryfall_id: 'other' } });
    await flushPromises();
    expect(wrapper.find(FOIL).exists()).toBe(false);
  });

  it('shows no price on an offer without a known price', async () => {
    getCardOffersMock.mockResolvedValue({ items: [offer({ selling_price: null })], total: 1 });
    wrapper = mount(CardDetailModal, { props: { card: baseCard }, global: { stubs } });
    await flushPromises();
    expect(offerRows()[0]!.text()).not.toContain('€');
  });

  it('puts the reserved offers last, in the order of the prices, without a trade button', async () => {
    getCardOffersMock.mockResolvedValue({
      items: [
        offer({ owner_username: 'r1', reserved: true, selling_price: 10 }),
        offer({ owner_username: 'a', selling_price: 20 }),
        offer({ owner_username: 'r2', reserved: true, selling_price: 30 }),
        offer({ owner_username: 'b', selling_price: 40 }),
      ],
      total: 4,
    });
    wrapper = mount(CardDetailModal, { props: { card: baseCard }, global: { stubs } });
    await flushPromises();
    const rows = offerRows();
    expect(rows.map((r) => r.text().match(/r1|r2|a|b/)![0])).toEqual(['a', 'b', 'r1', 'r2']);
    expect(rows[0]!.find('button').exists()).toBe(true);
    expect(rows[2]!.find('button').exists()).toBe(false);
    expect(rows[2]!.text()).toContain('Réservée');
  });

  it('explains the reserved offers only when one is shown', async () => {
    getCardOffersMock.mockResolvedValue({ items: [offer()], total: 1 });
    wrapper = mount(CardDetailModal, { props: { card: baseCard }, global: { stubs } });
    await flushPromises();
    expect(wrapper.text()).not.toContain('engagée dans un échange déjà accepté');

    getCardOffersMock.mockResolvedValue({ items: [offer({ reserved: true })], total: 1 });
    await wrapper.setProps({ card: { ...baseCard, scryfall_id: 'other' } });
    await flushPromises();
    expect(wrapper.text()).toContain('engagée dans un échange déjà accepté');
  });

  it('lists offers without highlighting a best one', async () => {
    getCardOffersMock.mockResolvedValue({ items: [offer()], total: 1 });
    wrapper = mount(CardDetailModal, { props: { card: baseCard }, global: { stubs } });
    await flushPromises();
    expect(wrapper.text()).not.toContain('Meilleure offre');
  });

  it.each([
    [1, '1 offre'],
    [3, '3 offres'],
  ])('counts offers, not players (%s offers)', async (total, text) => {
    getCardOffersMock.mockResolvedValue({
      items: Array.from({ length: total }, (_, i) => offer({ owner_username: `p${i}` })),
      total,
    });
    wrapper = mount(CardDetailModal, { props: { card: baseCard }, global: { stubs } });
    await flushPromises();
    expect(wrapper.text()).toContain(text);
  });

  it('counts the total of the API, not the offers shown', async () => {
    getCardOffersMock.mockResolvedValue({ items: [offer()], total: 25 });
    wrapper = mount(CardDetailModal, { props: { card: baseCard }, global: { stubs } });
    await flushPromises();
    expect(wrapper.text()).toContain('25 offres');
  });

  it('has no offers section without any offer', async () => {
    wrapper = mount(CardDetailModal, { props: { card: baseCard }, global: { stubs } });
    await flushPromises();
    expect(wrapper.find('[data-testid="card-offers"]').exists()).toBe(false);
    expect(wrapper.text()).not.toContain('offre');
  });

  it('has no offers section while the offers load', async () => {
    getCardOffersMock.mockReturnValue(new Promise(() => {}));
    wrapper = mount(CardDetailModal, { props: { card: baseCard }, global: { stubs } });
    await flushPromises();
    expect(wrapper.find('[data-testid="card-offers"]').exists()).toBe(false);
    expect(wrapper.text()).not.toContain('offre');
  });

  it('has no offers section when the offers failed to load', async () => {
    getCardOffersMock.mockRejectedValue(new Error('boom'));
    wrapper = mount(CardDetailModal, { props: { card: baseCard }, global: { stubs } });
    await flushPromises();
    expect(wrapper.find('[data-testid="card-offers"]').exists()).toBe(false);
  });

  it('adds to the trade the language and finish of the offer, not those of the card', async () => {
    createTradeMock.mockResolvedValue({ id: 'trade-1' });
    addCardMock.mockResolvedValue(undefined);
    getCardOffersMock.mockResolvedValue({
      items: [offer({ language_code: 'JA', foil: true })],
      total: 1,
    });
    wrapper = mount(CardDetailModal, {
      props: { card: { ...baseCard, language_code: 'FR', foil: false } },
      global: { stubs },
    });
    await flushPromises();
    await wrapper.find('[data-testid="card-offer"] button').trigger('click');
    await flushPromises();
    expect(createTradeMock).toHaveBeenCalledWith('alice');
    expect(addCardMock).toHaveBeenCalledWith('trade-1', {
      set_code: 'neo',
      collector_number: '123',
      language_code: 'JA',
      foil: true,
      owner_username: 'alice',
    });
  });

  it('shows the loader only on the touched offer when a player has several offers', async () => {
    createTradeMock.mockReturnValue(new Promise(() => {}));
    getCardOffersMock.mockResolvedValue({
      items: [offer({ foil: false }), offer({ foil: true })],
      total: 2,
    });
    wrapper = mount(CardDetailModal, { props: { card: baseCard }, global: { stubs } });
    await flushPromises();
    const rows = wrapper.findAll('[data-testid="card-offer"]');
    await rows[1]!.find('button').trigger('click');
    expect(rows[0]!.find('button').text()).toBe('Échanger');
    expect(rows[1]!.find('button').text()).not.toBe('Échanger');
  });

  it('says the prices and the offers failed to load for the card on screen', async () => {
    getCardPriceHistoryMock.mockRejectedValue(new Error('boom'));
    wrapper = mount(CardDetailModal, {
      props: { card: baseCard },
      global: { stubs },
    });
    await flushPromises();
    expect(showErrorMock).toHaveBeenCalledTimes(1);
    expect(showErrorMock.mock.calls[0]?.[0]).toBe('Impossible de charger les prix et les offres');
  });

  it('stays silent when the load that fails is for a card the player has already left', async () => {
    let failFirstLoad: (reason: unknown) => void = () => {};
    getCardPriceHistoryMock.mockReturnValueOnce(
      new Promise((_, reject) => {
        failFirstLoad = reject;
      }),
    );
    wrapper = mount(CardDetailModal, {
      props: { card: baseCard },
      global: { stubs },
    });
    await wrapper.setProps({
      card: { ...baseCard, scryfall_id: 'scryfall-2', name: 'Other Card' },
    });
    await flushPromises();

    failFirstLoad(new Error('boom'));
    await flushPromises();

    expect(showErrorMock).not.toHaveBeenCalled();
  });

  it('ignores the answer of a load for a card the player has already left', async () => {
    let answerFirstLoad: (offers: unknown) => void = () => {};
    getCardOffersMock.mockReturnValueOnce(
      new Promise((resolve) => {
        answerFirstLoad = resolve;
      }),
    );
    wrapper = mount(CardDetailModal, { props: { card: baseCard }, global: { stubs } });
    getCardOffersMock.mockResolvedValue({ items: [], total: 0 });
    await wrapper.setProps({
      card: { ...baseCard, scryfall_id: 'scryfall-2', name: 'Other Card' },
    });
    await flushPromises();

    answerFirstLoad({ items: [offer({ owner_username: 'stale' })], total: 1 });
    await flushPromises();

    expect(wrapper.text()).not.toContain('stale');
    expect(wrapper.find('[data-testid="card-offers"]').exists()).toBe(false);
  });

  describe('the copies by binder', () => {
    const ownedCard: CollectionCard = {
      ...baseCard,
      collection_entry: { quantity: 4, purchase_price: null, added_at: '2026-01-05T10:00:00Z' },
    };
    const entry = (overrides: Partial<CollectionEntryDetail> = {}): CollectionEntryDetail => ({
      id: 'entry-1',
      language_code: 'FR',
      foil: false,
      binder: { id: 'b1', name: 'Staples' },
      quantity: 2,
      purchase_price: null,
      added_at: '2026-01-05T10:00:00Z',
      ...overrides,
    });
    const rows = () => wrapper!.findAll('[data-testid="binder-entry"]');

    it('reads the copies of the impression, whatever their language', async () => {
      wrapper = mount(CardDetailModal, { props: { card: ownedCard }, global: { stubs } });
      await flushPromises();
      expect(getImpressionEntriesMock).toHaveBeenCalledExactlyOnceWith('neo', '123');
    });

    it('shows the copies of a card opened from a search result, with their language', async () => {
      getImpressionEntriesMock.mockResolvedValue({
        entries: [
          entry({ id: 'e1', language_code: 'FR', quantity: 1, purchase_price: 100 }),
          entry({ id: 'e2', language_code: 'JA', quantity: 2, purchase_price: 400 }),
        ],
      });
      wrapper = mount(CardDetailModal, { props: { card: baseCard }, global: { stubs } });
      await flushPromises();

      expect(wrapper.text()).toContain('Dans ma collection');
      expect(rows()).toHaveLength(2);
      expect(rows()[0]!.text()).toContain('FR');
      expect(rows()[1]!.text()).toContain('JA');
    });

    it('hides the section when the player has no copy of the impression', async () => {
      wrapper = mount(CardDetailModal, { props: { card: baseCard }, global: { stubs } });
      await flushPromises();

      expect(wrapper.text()).not.toContain('Dans ma collection');
    });

    it('shows no summary, only one row per copy', async () => {
      getImpressionEntriesMock.mockResolvedValue({ entries: [entry({ purchase_price: 100 })] });
      wrapper = mount(CardDetailModal, { props: { card: ownedCard }, global: { stubs } });
      await flushPromises();

      expect(wrapper.find('dl').exists()).toBe(false);
      expect(wrapper.text()).not.toContain('Exemplaires');
      expect(wrapper.text()).not.toContain("Prix d'achat");
    });

    describe('the amounts of a row', () => {
      const withTrend = (trend: number | null): CollectionCard => ({
        ...baseCard,
        price_guide: trend == null ? null : { low: null, avg: null, trend },
      });
      const mountWith = async (card: CollectionCard, entries: CollectionEntryDetail[]) => {
        getImpressionEntriesMock.mockResolvedValue({ entries });
        wrapper = mount(CardDetailModal, { props: { card }, global: { stubs } });
        await flushPromises();
      };

      it('shows the paid price, the trend and the signed spread of one copy on a x2 row', async () => {
        await mountWith(withTrend(2800), [entry({ quantity: 2, purchase_price: 2410 })]);

        const row = rows()[0]!;
        expect(row.text()).toContain(`payé ${formatPrice(2410)}`);
        expect(row.find('[data-testid="entry-trend"]').text()).toBe(formatPrice(2800));
        expect(row.find('[data-testid="entry-spread"]').text()).toBe(`+${formatPrice(390)}`);
      });

      it('shows a gain in green, a loss in red and a spread under 3 % in grey', async () => {
        await mountWith(withTrend(1000), [
          entry({ id: 'gain', purchase_price: 500 }),
          entry({ id: 'loss', purchase_price: 2000 }),
          entry({ id: 'par', purchase_price: 1010 }),
        ]);

        const spread = (i: number) => rows()[i]!.find('[data-testid="entry-spread"]');
        expect(spread(0).classes()).toContain('text-emerald-600');
        expect(spread(0).classes()).toContain('dark:text-emerald-400');
        expect(spread(1).classes()).toContain('text-red-500');
        expect(spread(1).text()).toBe(`−${formatPrice(1000)}`);
        expect(spread(2).classes()).toContain('text-slate-500');
        expect(spread(2).classes()).toContain('dark:text-slate-400');
        expect(spread(2).text()).toBe(`−${formatPrice(10)}`);
      });

      it('shows the trend alone for a copy without a purchase price', async () => {
        await mountWith(withTrend(1000), [entry({ purchase_price: null })]);

        const row = rows()[0]!;
        expect(row.text()).not.toContain('payé');
        expect(row.find('[data-testid="entry-trend"]').text()).toBe(formatPrice(1000));
        expect(row.find('[data-testid="entry-spread"]').exists()).toBe(false);
      });

      it('shows the paid price alone, never a 0 €, when the trend is unknown', async () => {
        await mountWith(withTrend(null), [entry({ purchase_price: 2410 })]);

        const row = rows()[0]!;
        expect(row.text()).toContain(`payé ${formatPrice(2410)}`);
        expect(row.find('[data-testid="entry-trend"]').exists()).toBe(false);
        expect(row.find('[data-testid="entry-spread"]').exists()).toBe(false);
        expect(row.text()).not.toMatch(/(?<![\d,])0 €/);
      });

      it('has no chevron and no link or button: the rows are read only', async () => {
        await mountWith(withTrend(1000), [entry({ purchase_price: 500 })]);

        expect(rows()[0]!.find('button, a, [role="button"]').exists()).toBe(false);
      });
    });

    describe('the trend of the other finish', () => {
      const otherFinishHistory = [
        { date: '2026-03-01', low: 1, avg: 1, trend: 7000 },
        { date: '2026-03-15', low: 1, avg: 1, trend: 9000 },
      ];
      const trendCard: CollectionCard = {
        ...baseCard,
        price_guide: { low: null, avg: null, trend: 1000 },
      };
      const historyByFinish = (other: () => Promise<unknown>) =>
        getCardPriceHistoryMock.mockImplementation((_s, _n, params: { foil: boolean }) =>
          params.foil ? other() : Promise.resolve([]),
        );

      it('reads the last point of the history of that finish for its rows', async () => {
        historyByFinish(() => Promise.resolve(otherFinishHistory));
        getImpressionEntriesMock.mockResolvedValue({
          entries: [
            entry({ id: 'e1', foil: false, purchase_price: 500 }),
            entry({ id: 'e2', foil: true, purchase_price: 5000 }),
          ],
        });
        wrapper = mount(CardDetailModal, { props: { card: trendCard }, global: { stubs } });
        await flushPromises();

        const [normal, foil] = [rows()[0]!, rows()[1]!];
        expect(normal.find('[data-testid="entry-trend"]').text()).toBe(formatPrice(1000));
        expect(foil.find('[data-testid="entry-trend"]').text()).toBe(formatPrice(9000));
        expect(foil.find('[data-testid="entry-spread"]').text()).toBe(`+${formatPrice(4000)}`);
        expect(getCardPriceHistoryMock).toHaveBeenCalledWith(
          'neo',
          '123',
          expect.objectContaining({ foil: true }),
        );
      });

      it('shows trend and spread for a player who only has the other finish', async () => {
        historyByFinish(() => Promise.resolve(otherFinishHistory));
        getImpressionEntriesMock.mockResolvedValue({
          entries: [entry({ foil: true, purchase_price: 5000 })],
        });
        wrapper = mount(CardDetailModal, { props: { card: trendCard }, global: { stubs } });
        await flushPromises();

        expect(rows()[0]!.find('[data-testid="entry-trend"]').text()).toBe(formatPrice(9000));
        expect(rows()[0]!.find('[data-testid="entry-spread"]').exists()).toBe(true);
      });

      it('makes no second read when the player only has the finish on screen', async () => {
        getImpressionEntriesMock.mockResolvedValue({ entries: [entry({ foil: false })] });
        wrapper = mount(CardDetailModal, { props: { card: trendCard }, global: { stubs } });
        await flushPromises();

        expect(getCardPriceHistoryMock).toHaveBeenCalledTimes(1);
      });

      it('shows no trend nor spread when the last point of that finish is 0, which the API gives for an unknown trend', async () => {
        historyByFinish(() =>
          Promise.resolve([
            { date: '2026-03-01', low: 1, avg: 1, trend: 7000 },
            { date: '2026-03-15', low: 0, avg: 0, trend: 0 },
          ]),
        );
        getImpressionEntriesMock.mockResolvedValue({
          entries: [entry({ foil: true, purchase_price: 5000 })],
        });
        wrapper = mount(CardDetailModal, { props: { card: trendCard }, global: { stubs } });
        await flushPromises();

        const row = rows()[0]!;
        expect(row.find('[data-testid="entry-trend"]').exists()).toBe(false);
        expect(row.find('[data-testid="entry-spread"]').exists()).toBe(false);
        expect(row.text()).toContain(`payé ${formatPrice(5000)}`);
        expect(row.text()).not.toMatch(/(?<![\d,])0 €/);
      });

      it('ignores the answer for a card the player has already left', async () => {
        let answerFirstRead: (history: unknown) => void = () => {};
        let foilReads = 0;
        getCardPriceHistoryMock.mockImplementation((_s, _n, params: { foil: boolean }) => {
          if (!params.foil || ++foilReads > 1) return Promise.resolve([]);
          return new Promise((resolve) => {
            answerFirstRead = resolve;
          });
        });
        getImpressionEntriesMock.mockResolvedValue({
          entries: [entry({ foil: true, purchase_price: 5000 })],
        });
        wrapper = mount(CardDetailModal, { props: { card: trendCard }, global: { stubs } });
        await flushPromises();
        await wrapper.setProps({
          card: { ...trendCard, scryfall_id: 'scryfall-2', name: 'Other Card' },
        });
        await flushPromises();

        answerFirstRead(otherFinishHistory);
        await flushPromises();

        expect(rows()[0]!.find('[data-testid="entry-trend"]').exists()).toBe(false);
      });

      it('shows the rows without trend nor spread, and no error, when that read fails', async () => {
        historyByFinish(() => Promise.reject(new Error('boom')));
        getImpressionEntriesMock.mockResolvedValue({
          entries: [
            entry({ id: 'e1', foil: false, purchase_price: 500 }),
            entry({ id: 'e2', foil: true, purchase_price: 5000 }),
          ],
        });
        wrapper = mount(CardDetailModal, { props: { card: trendCard }, global: { stubs } });
        await flushPromises();

        expect(rows()).toHaveLength(2);
        expect(rows()[0]!.find('[data-testid="entry-trend"]').exists()).toBe(true);
        expect(rows()[1]!.find('[data-testid="entry-trend"]').exists()).toBe(false);
        expect(rows()[1]!.find('[data-testid="entry-spread"]').exists()).toBe(false);
        expect(rows()[1]!.text()).toContain(`payé ${formatPrice(5000)}`);
        expect(showErrorMock).not.toHaveBeenCalled();
      });
    });

    it('keeps the prices and the offers when the copies cannot be read', async () => {
      getImpressionEntriesMock.mockRejectedValue(new Error('boom'));
      getCardOffersMock.mockResolvedValue({ items: [offer()], total: 1 });
      wrapper = mount(CardDetailModal, {
        props: {
          card: { ...baseCard, price_guide: { trend: 1234 } as CollectionCard['price_guide'] },
        },
        global: { stubs },
      });
      await flushPromises();

      expect(wrapper.find('[data-testid="card-trend-price"]').text()).toBe(formatPrice(1234));
      expect(wrapper.findAll('[data-testid="card-offer"]')).toHaveLength(1);
      expect(wrapper.text()).not.toContain('Dans ma collection');
    });

    it('hides the section while the copies are being read, whatever the list item says', async () => {
      getImpressionEntriesMock.mockReturnValue(new Promise(() => {}));
      wrapper = mount(CardDetailModal, { props: { card: ownedCard }, global: { stubs } });
      await flushPromises();

      expect(wrapper.text()).not.toContain('Dans ma collection');
    });

    it('hides the section when the copies are read and there are none, whatever the list item says', async () => {
      wrapper = mount(CardDetailModal, { props: { card: ownedCard }, global: { stubs } });
      await flushPromises();

      expect(wrapper.text()).not.toContain('Dans ma collection');
    });

    it('lists each copy with the name of its binder, its finish and its quantity', async () => {
      getImpressionEntriesMock.mockResolvedValue({
        entries: [
          entry(),
          entry({ id: 'entry-2', foil: true, binder: { id: 'b2', name: 'Trades' }, quantity: 1 }),
        ],
      });
      wrapper = mount(CardDetailModal, {
        props: { card: ownedCard },
        global: { stubs },
      });
      await flushPromises();

      expect(rows()).toHaveLength(2);
      expect(rows()[0]!.text()).toContain('Staples');
      expect(rows()[0]!.text()).toContain('×2');
      expect(rows()[0]!.find(FOIL).exists()).toBe(false);
      expect(rows()[1]!.text()).toContain('Trades');
      expect(rows()[1]!.text()).toContain('×1');
      expect(rows()[1]!.find(FOIL).exists()).toBe(true);
    });

    it('says "Sans binder" for a copy stored in no binder', async () => {
      getImpressionEntriesMock.mockResolvedValue({ entries: [entry({ binder: null })] });
      wrapper = mount(CardDetailModal, { props: { card: ownedCard }, global: { stubs } });
      await flushPromises();

      expect(rows()).toHaveLength(1);
      expect(rows()[0]!.text()).toContain('Sans binder');
    });

    it('reports a failure to read the copies and hides the section', async () => {
      getImpressionEntriesMock.mockRejectedValue(new Error('boom'));
      wrapper = mount(CardDetailModal, { props: { card: ownedCard }, global: { stubs } });
      await flushPromises();

      expect(showErrorMock).toHaveBeenCalledWith(
        'Impossible de charger les binders',
        expect.any(String),
      );
      expect(rows()).toHaveLength(0);
      expect(wrapper.text()).not.toContain('Dans ma collection');
    });
  });
});
