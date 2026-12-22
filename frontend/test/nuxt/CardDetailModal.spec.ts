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

  describe('the price cards', () => {
    const history = (...trends: number[]) =>
      trends.map((trend, i) => ({
        date: `2026-03-${String(i + 1).padStart(2, '0')}`,
        low: trend - 100,
        avg: trend + 100,
        trend,
      }));
    const historiesByFinish = (normal: unknown, foil: unknown) =>
      getCardPriceHistoryMock.mockImplementation((_s, _n, params: { foil: boolean }) =>
        Promise.resolve(params.foil ? foil : normal),
      );
    const priceCards = () => wrapper!.findAll('[data-testid="price-card"]');
    const dots = () => wrapper!.findAll('[data-testid="price-dot"]');
    const trendOf = (card: ReturnType<typeof priceCards>[number]) =>
      card.find('[data-testid="card-trend-price"]');
    const variationOf = (card: ReturnType<typeof priceCards>[number]) =>
      card.find('[data-testid="card-variation"]');

    const open = async (card: CollectionCard = baseCard) => {
      wrapper = mount(CardDetailModal, { props: { card }, global: { stubs } });
      await flushPromises();
    };

    it('reads the history of both finishes of the impression over the last 30 days', async () => {
      vi.useFakeTimers({ toFake: ['Date'] });
      vi.setSystemTime(new Date(2026, 2, 15));
      await open();

      expect(getCardPriceHistoryMock).toHaveBeenCalledTimes(2);
      for (const foil of [false, true]) {
        expect(getCardPriceHistoryMock).toHaveBeenCalledWith('neo', '123', {
          foil,
          start_date: '2026-02-14',
          end_date: '2026-03-15',
        });
      }
    });

    it('shows the normal card then the foil one, each with its trend, low and average of the last point', async () => {
      historiesByFinish(history(1000, 1200), history(3000, 2400));
      await open({ ...baseCard, price_guide: { low: null, avg: null, trend: 4321 } });

      const [normal, foil] = [priceCards()[0]!, priceCards()[1]!];
      expect(priceCards()).toHaveLength(2);
      expect(normal.text()).toContain('Tendance normale');
      expect(normal.find(FOIL).exists()).toBe(false);
      expect(trendOf(normal).text()).toBe(formatPrice(1200));
      expect(normal.text()).toContain(`bas ${formatPrice(1100)}`);
      expect(normal.text()).toContain(`moyenne ${formatPrice(1300)}`);
      expect(foil.text()).toContain('Tendance foil');
      expect(foil.find(FOIL).exists()).toBe(true);
      expect(trendOf(foil).text()).toBe(formatPrice(2400));
      expect(foil.text()).toContain('30 derniers jours · Cardmarket');
    });

    it('shows the variation from the first to the last point, red on a drop even on the foil card', async () => {
      historiesByFinish(history(100000, 101200), history(1000, 800));
      await open();

      expect(variationOf(priceCards()[0]!).text()).toBe('▴ +1,2 %');
      expect(variationOf(priceCards()[0]!).classes()).toContain('text-primary');
      expect(variationOf(priceCards()[1]!).text()).toBe('▾ −20,0 %');
      expect(variationOf(priceCards()[1]!).classes()).toContain('text-red-500');
    });

    it('draws the detailed graph of each finish, tinted for the foil one only', async () => {
      historiesByFinish(history(1000, 1200), history(3000, 2400));
      await open();

      const graphs = wrapper!.findAllComponents({ name: 'EnvelopeGraph' });
      expect(graphs.map((g) => [g.props('detail'), g.props('tint')])).toEqual([
        [true, undefined],
        [true, 'foil'],
      ]);
    });

    /** The finish whose card is in front, as both the screen reader and the dots tell it. */
    const expectShown = (foil: boolean) => {
      const hidden = priceCards().map((c) => c.attributes('aria-hidden'));
      expect(hidden).toEqual(foil ? ['true', 'false'] : ['false', 'true']);
      const current = dots().map((d) => d.attributes('aria-current'));
      expect(current).toEqual(foil ? ['false', 'true'] : ['true', 'false']);
    };
    const bothFinishes = () => historiesByFinish(history(1000, 1200), history(3000, 2400));

    it.each([false, true])('opens on the finish of the card (foil: %s)', async (foil) => {
      bothFinishes();
      await open({ ...baseCard, foil });

      expectShown(foil);
    });

    it('changes finish with the dots, labelled buttons, and with the neighbour card', async () => {
      bothFinishes();
      await open();
      expect(dots().map((d) => [d.element.tagName, d.attributes('aria-label')])).toEqual([
        ['BUTTON', 'Afficher le prix normal'],
        ['BUTTON', 'Afficher le prix foil'],
      ]);

      await dots()[1]!.trigger('click');
      expectShown(true);
      await priceCards()[0]!.trigger('click');
      expectShown(false);
    });

    it('changes nothing but the price card when the finish changes', async () => {
      bothFinishes();
      getImpressionEntriesMock.mockResolvedValue({
        entries: [
          {
            id: 'e1',
            language_code: 'FR',
            foil: false,
            binder: null,
            quantity: 2,
            purchase_price: 500,
            added_at: '2026-01-05T10:00:00Z',
          },
        ],
      });
      getCardOffersMock.mockResolvedValue({ items: [offer()], total: 1 });
      await open();
      const around = () =>
        ['binder-entry', 'card-offers'].map(
          (id) => wrapper!.find(`[data-testid="${id}"]`).element.outerHTML,
        );
      const before = around();

      await dots()[1]!.trigger('click');

      expect(around()).toEqual(before);
      expect(wrapper!.find('h3').element.parentElement!.querySelector(FOIL)).toBeNull();
      expect(getCardPriceHistoryMock).toHaveBeenCalledTimes(2);
      expect(getCardOffersMock).toHaveBeenCalledTimes(1);
    });

    it.each([
      [false, 'smooth'],
      [true, 'auto'],
    ])('moves at once when the system asks for reduced motion (%s)', async (reduce, behavior) => {
      vi.spyOn(window, 'matchMedia').mockReturnValue({ matches: reduce } as MediaQueryList);
      bothFinishes();
      await open();
      const scrollTo = vi.spyOn(Element.prototype, 'scrollTo');

      await dots()[1]!.trigger('click');

      expect(scrollTo).toHaveBeenCalledWith(expect.objectContaining({ behavior }));
      vi.restoreAllMocks();
    });

    it.each([
      ['normale', history(1000, 1200), []],
      ['foil', [], history(3000, 2400)],
    ])(
      'gives the whole width to the %s card, without dots, when the other finish has no price',
      async (name, normal, foil) => {
        historiesByFinish(normal, foil);
        await open({ ...baseCard, foil: name === 'normale' });

        expect(priceCards()).toHaveLength(1);
        expect(priceCards()[0]!.text()).toContain(`Tendance ${name}`);
        expect(priceCards()[0]!.attributes('aria-hidden')).toBe('false');
        expect(dots()).toHaveLength(0);
      },
    );

    it.each([false, true])(
      'shows a single empty card, of the finish of the card (foil: %s), without any price',
      async (foil) => {
        await open({ ...baseCard, foil });

        expect(priceCards()).toHaveLength(1);
        expect(priceCards()[0]!.text()).toContain(foil ? 'Tendance foil' : 'Tendance normale');
        expect(priceCards()[0]!.text()).toContain("Pas encore assez d'historique");
        expect(priceCards()[0]!.text()).not.toContain('€');
        expect(trendOf(priceCards()[0]!).text()).toBe('—');
        expect(priceCards()[0]!.text()).toContain('bas —');
        expect(priceCards()[0]!.text()).toContain('moyenne —');
        expect(dots()).toHaveLength(0);
      },
    );

    it('shows the price of a single point, without curve nor variation', async () => {
      historiesByFinish(history(1200), []);
      await open();

      const card = priceCards()[0]!;
      expect(trendOf(card).text()).toBe(formatPrice(1200));
      expect(card.text()).toContain("Pas encore assez d'historique");
      expect(variationOf(card).exists()).toBe(false);
      expect(wrapper!.findComponent({ name: 'EnvelopeGraph' }).exists()).toBe(false);
    });

    it('keeps the card of a finish whose read failed, and the rest of the sheet, without a toast', async () => {
      getCardPriceHistoryMock.mockImplementation((_s, _n, params: { foil: boolean }) =>
        params.foil ? Promise.reject(new Error('boom')) : Promise.resolve(history(1000, 1200)),
      );
      getCardOffersMock.mockResolvedValue({ items: [offer()], total: 1 });
      await open();

      expect(priceCards()).toHaveLength(2);
      expect(trendOf(priceCards()[0]!).text()).toBe(formatPrice(1200));
      expect(priceCards()[1]!.text()).toContain('Historique indisponible');
      expect(trendOf(priceCards()[1]!).text()).toBe('—');
      expect(priceCards()[1]!.text()).toContain('bas —');
      expect(priceCards()[1]!.text()).toContain('moyenne —');
      expect(wrapper!.findAll('[data-testid="card-offer"]')).toHaveLength(1);
      expect(showErrorMock).not.toHaveBeenCalled();
    });

    it('shows a single failed card, over the whole width, when the other finish has no price', async () => {
      getCardPriceHistoryMock.mockImplementation((_s, _n, params: { foil: boolean }) =>
        params.foil ? Promise.reject(new Error('boom')) : Promise.resolve([]),
      );
      await open();

      expect(priceCards()).toHaveLength(1);
      expect(priceCards()[0]!.text()).toContain('Tendance foil');
      expect(priceCards()[0]!.text()).toContain('Historique indisponible');
      expect(priceCards()[0]!.classes()).toContain('basis-full');
      expect(priceCards()[0]!.attributes('aria-hidden')).toBe('false');
      expect(dots()).toHaveLength(0);
    });

    it('shows a single waiting card until both finishes have answered', async () => {
      let answerFoil: (entries: unknown) => void = () => {};
      historiesByFinish(
        history(1000, 1200),
        new Promise((resolve) => {
          answerFoil = resolve;
        }),
      );
      await open();

      const waiting = () => wrapper!.find('[data-testid="price-card-pending"]');
      expect(waiting().text()).toContain('Chargement…');
      expect(waiting().text()).not.toContain('—');
      expect(priceCards()).toHaveLength(0);

      answerFoil(history(3000, 2400));
      await flushPromises();
      expect(waiting().exists()).toBe(false);
      expect(priceCards()).toHaveLength(2);
    });

    it('ignores the history of a card the player has already left', async () => {
      let answerFirstRead: (entries: unknown) => void = () => {};
      getCardPriceHistoryMock.mockReturnValueOnce(
        new Promise((resolve) => {
          answerFirstRead = resolve;
        }),
      );
      await open();
      await wrapper!.setProps({ card: { ...baseCard, scryfall_id: 'scryfall-2' } });
      await flushPromises();

      answerFirstRead(history(1000, 1200));
      await flushPromises();

      expect(wrapper!.text()).not.toContain(formatPrice(1200));
    });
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

  it('says the offers failed to load for the card on screen', async () => {
    getCardOffersMock.mockRejectedValue(new Error('boom'));
    wrapper = mount(CardDetailModal, {
      props: { card: baseCard },
      global: { stubs },
    });
    await flushPromises();
    expect(showErrorMock).toHaveBeenCalledTimes(1);
    expect(showErrorMock.mock.calls[0]?.[0]).toBe('Impossible de charger les offres');
  });

  it('stays silent when the load that fails is for a card the player has already left', async () => {
    let failFirstLoad: (reason: unknown) => void = () => {};
    getCardOffersMock.mockReturnValueOnce(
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
      // The history of the normal finish ending on `trend`; `null`: no price at all.
      const withTrend = (trend: number | null) =>
        trend == null ? [] : [{ date: '2026-03-15', low: trend, avg: trend, trend }];
      const mountWith = async (history: unknown[], entries: CollectionEntryDetail[]) => {
        getCardPriceHistoryMock.mockImplementation((_s, _n, params: { foil: boolean }) =>
          Promise.resolve(params.foil ? [] : history),
        );
        getImpressionEntriesMock.mockResolvedValue({ entries });
        wrapper = mount(CardDetailModal, { props: { card: baseCard }, global: { stubs } });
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

    describe('the trend of each finish', () => {
      const normalHistory = [{ date: '2026-03-15', low: 1, avg: 1, trend: 1000 }];
      const foilHistory = [
        { date: '2026-03-01', low: 1, avg: 1, trend: 7000 },
        { date: '2026-03-15', low: 1, avg: 1, trend: 9000 },
      ];
      const historyOfFoil = (foil: () => Promise<unknown>) =>
        getCardPriceHistoryMock.mockImplementation((_s, _n, params: { foil: boolean }) =>
          params.foil ? foil() : Promise.resolve(normalHistory),
        );
      // A card whose price guide disagrees with the history: the rows follow the history.
      const trendCard: CollectionCard = {
        ...baseCard,
        price_guide: { low: null, avg: null, trend: 4321 },
      };

      it('reads each row on the last point of the history of its finish, without a further read', async () => {
        historyOfFoil(() => Promise.resolve(foilHistory));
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
        expect(getCardPriceHistoryMock).toHaveBeenCalledTimes(2);
      });

      it.each([
        ['has no price', () => Promise.resolve([])],
        ['cannot be read', () => Promise.reject(new Error('boom'))],
      ])('shows no trend nor spread on the rows of a finish that %s', async (_, foil) => {
        historyOfFoil(foil);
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
      getCardPriceHistoryMock.mockResolvedValue([
        { date: '2026-03-15', low: 1, avg: 1, trend: 1234 },
      ]);
      wrapper = mount(CardDetailModal, { props: { card: baseCard }, global: { stubs } });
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
