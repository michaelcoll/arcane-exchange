/** Tailwind color backed by a main.css token, keeping the opacity modifier (`border-primary/40`). */
const tokenColor = (token: string) =>
  `color-mix(in oklch, var(${token}) calc(<alpha-value> * 100%), transparent)`;

const roleColor = (role: 'primary' | 'secondary') => ({
  DEFAULT: tokenColor(`--${role}`),
  ...Object.fromEntries(
    ['soft', 'dim', 'fill', 'fill-2', 'line', 'glow', 'ink'].map((variant) => [
      variant,
      tokenColor(`--${role}-${variant}`),
    ]),
  ),
});

export default defineNuxtConfig({
  compatibilityDate: '2025-07-15',
  ssr: false,
  devtools: { enabled: true },
  sourcemap: { client: 'hidden' },
  app: {
    head: {
      title: 'Arcane Exchange',
      link: [
        { rel: 'icon', type: 'image/png', href: '/favicon-96x96.png?v=20260719', sizes: '96x96' },
        {
          rel: 'icon',
          type: 'image/svg+xml',
          href: '/favicon.svg?v=20260719',
        },
        {
          rel: 'shortcut icon',
          href: '/favicon.ico?v=20260719',
        },
        {
          rel: 'apple-touch-icon',
          href: '/apple-touch-icon.png?v=20260719',
          sizes: '180x180',
        },
        {
          rel: 'manifest',
          href: '/site.webmanifest?v=20260719',
        },
      ],
      meta: [
        { name: 'application-name', content: 'Arcane Exchange' },
        { name: 'apple-mobile-web-app-title', content: 'Arcane Exchange' },
        { name: 'apple-mobile-web-app-capable', content: 'yes' },
        { name: 'apple-mobile-web-app-status-bar-style', content: 'black-translucent' },
        { name: 'viewport', content: 'width=device-width, initial-scale=1, viewport-fit=cover' },
        {
          name: 'theme-color',
          content: '#0f1414',
          media: '(prefers-color-scheme: dark)',
        },
        {
          name: 'theme-color',
          content: '#edeff5',
          media: '(prefers-color-scheme: light)',
        },
      ],
    },
  },
  modules: [
    '@nuxtjs/tailwindcss',
    '@nuxt/icon',
    '@nuxt/eslint',
    '@sentry/nuxt/module',
    '@nuxt/fonts',
    '@clerk/nuxt',
    '@vueuse/nuxt',
    '@nuxt/test-utils/module',
    'nuxt-security',
  ],
  runtimeConfig: {
    public: {
      apiBase: '/api/v1',
    },
  },
  // Keyrune (set symbols) is served by the app, see ios-app/ArcaneExchange/Support/Fonts/README.md.
  css: ['~/assets/keyrune/keyrune.css', '~/assets/css/main.css'],
  fonts: {
    families: [
      { name: 'Space Grotesk', provider: 'google', weights: [400, 500, 600, 700] },
      { name: 'Hanken Grotesk', provider: 'google', weights: [400, 500, 600, 700, 800] },
      { name: 'JetBrains Mono', provider: 'google', weights: [400, 500, 600, 700] },
    ],
  },
  tailwindcss: {
    // Tailwind right after Keyrune, not before: `.ss` (font-size, line-height) has the same
    // specificity as `text-lg` and the like, and the utilities must keep winning.
    // `~/assets/css/tailwind.css` does not exist here: it is the module's default path, and the
    // module falls back to Tailwind's own file.
    cssPath: [
      '~/assets/css/tailwind.css',
      { injectPosition: { after: '~/assets/keyrune/keyrune.css' } },
    ],
    config: {
      darkMode: 'class',
      content: [
        './app/components/**/*.{vue,js,ts}',
        './app/layouts/**/*.vue',
        './app/pages/**/*.vue',
        './app/app.vue',
        './app/**/*.{vue,js,ts}',
      ],
      theme: {
        extend: {
          fontFamily: {
            display: ['Space Grotesk', 'system-ui', 'sans-serif'],
            sans: ['Hanken Grotesk', 'system-ui', 'sans-serif'],
            mono: ['JetBrains Mono', 'ui-monospace', 'monospace'],
          },
          fontSize: {
            // micro labels (mono uppercase)
            '2xs': ['0.625rem', { lineHeight: '1rem' }], // 10px
          },
          colors: {
            primary: roleColor('primary'),
            secondary: roleColor('secondary'),
            foil: {
              DEFAULT: tokenColor('--foil'),
              ink: tokenColor('--foil-ink'),
              fill: tokenColor('--foil-fill'),
              line: tokenColor('--foil-line'),
              glow: tokenColor('--foil-glow'),
            },
            rarity: {
              common: tokenColor('--rarity-common'),
              uncommon: tokenColor('--rarity-uncommon'),
              rare: tokenColor('--rarity-rare'),
              mythic: tokenColor('--rarity-mythic'),
              special: tokenColor('--rarity-special'),
            },
          },
        },
      },
    },
  },
  sentry: {
    org: process.env.SENTRY_ORG,
    project: process.env.SENTRY_PROJECT_FRONT,
    authToken: process.env.SENTRY_AUTH_TOKEN,
    telemetry: false,
    sourcemaps: {
      filesToDeleteAfterUpload: [
        './**/*.map',
        '.*/**/public/**/*.map',
        '.output/**/public/**/*.map',
      ],
    },
  },
  nitro: {
    routeRules: {
      // Card images (server/routes/card-images): a collection page loads dozens at once, and
      // Cloudflare caches them — the default per-IP rate limit would only reject legit pages.
      '/card-images/**': {
        security: {
          rateLimiter: false,
        },
      },
      // Product images (server/routes/product-images): same folder, same reasons.
      '/product-images/**': {
        security: {
          rateLimiter: false,
        },
      },
      '/api/v1/**': {
        proxy: {
          to: `http://${process.env.NUXT_BACKEND_HOSTNAME}:8080/**`,
        },
        security: {
          // The backend already enforces its own CORS/rate-limiting/validation;
          // avoid nuxt-security's Nitro middleware double-handling proxied traffic.
          corsHandler: false,
          rateLimiter: false,
          xssValidator: false,
          requestSizeLimiter: {
            maxRequestSizeInBytes: 20_000_000,
            maxUploadFileRequestInBytes: 20_000_000,
          },
        },
      },
    },
  },
  security: {
    // Module defaults (Strict CSP + nonce, COEP: credentialless, frame-ancestors 'self', etc.)
    // are kept as-is; only the proxied API route above is scoped out. Revisit if Clerk's
    // hosted flows or any embedded widget need a frame-src/script-src exception.
    headers: {
      contentSecurityPolicy: {
        'img-src': [
          // Downloaded card and product images are served by the frontend itself (/card-images,
          // /product-images).
          "'self'",
          'data:',
          // The Catalogue's image of an impression without a downloaded one, loaded as is.
          'https://cards.scryfall.io',
          // Clerk-hosted avatars and OAuth provider icons on the sign-in/profile UI.
          'https://img.clerk.com',
        ],
      },
    },
  },
});
