/** @type {import('tailwindcss').Config} */
// Broom Design System - Tailwind mapping.
// Every utility resolves to the CSS custom properties in web/assets/ds.css,
// so the ten Broom palettes (html[data-ds-theme="nord"] ...) work in Tailwind too.
// Usage:  npx tailwindcss -i input.css -o out.css --config web/tailwind.config.js
module.exports = {
  content: ['./web/*.html', './web/assets/*.js'],
  darkMode: ['selector', '[data-ds-theme]'],
  theme: {
    extend: {
      colors: {
        bg: 'var(--ds-bg)',
        panel: 'var(--ds-panel)',
        surface: 'var(--ds-surface)',
        select: 'var(--ds-select)',
        border: 'var(--ds-border)',
        dim: 'var(--ds-dim)',
        text: 'var(--ds-text)',
        bright: 'var(--ds-bright)',
        ink: 'var(--ds-ink)',
        accent: { DEFAULT: 'var(--ds-accent)', 2: 'var(--ds-accent-2)' },
        ok: 'var(--ds-ok)',
        warn: 'var(--ds-warn)',
        bad: 'var(--ds-bad)',
        source: 'var(--ds-source)',
      },
      spacing: {
        0: 'var(--ds-space-0)',
        1: 'var(--ds-space-1)',
        2: 'var(--ds-space-2)',
        3: 'var(--ds-space-3)',
        4: 'var(--ds-space-4)',
        5: 'var(--ds-space-5)',
        6: 'var(--ds-space-6)',
        7: 'var(--ds-space-7)',
        8: 'var(--ds-space-8)',
        9: 'var(--ds-space-9)',
        10: 'var(--ds-space-10)',
        11: 'var(--ds-space-11)',
        12: 'var(--ds-space-12)',
      },
      fontSize: {
        '2xs': ['var(--ds-text-2xs)', { lineHeight: 'var(--ds-leading-snug)' }],
        xs: ['var(--ds-text-xs)', { lineHeight: 'var(--ds-leading-base)' }],
        sm: ['var(--ds-text-sm)', { lineHeight: 'var(--ds-leading-base)' }],
        base: ['var(--ds-text-base)', { lineHeight: 'var(--ds-leading-base)' }],
        md: ['var(--ds-text-md)', { lineHeight: 'var(--ds-leading-snug)' }],
        lg: ['var(--ds-text-lg)', { lineHeight: 'var(--ds-leading-snug)' }],
        xl: ['var(--ds-text-xl)', { lineHeight: 'var(--ds-leading-tight)' }],
        '2xl': ['var(--ds-text-2xl)', { lineHeight: 'var(--ds-leading-tight)' }],
        '3xl': ['var(--ds-text-3xl)', { lineHeight: 'var(--ds-leading-tight)' }],
        '4xl': ['var(--ds-text-4xl)', { lineHeight: 'var(--ds-leading-tight)' }],
      },
      fontFamily: {
        mono: 'var(--ds-font-mono)',
      },
      fontWeight: {
        normal: 'var(--ds-weight-normal)',
        medium: 'var(--ds-weight-medium)',
        bold: 'var(--ds-weight-bold)',
      },
      borderRadius: {
        xs: 'var(--ds-radius-xs)',
        sm: 'var(--ds-radius-sm)',
        md: 'var(--ds-radius-md)',
        lg: 'var(--ds-radius-lg)',
        pill: 'var(--ds-radius-pill)',
      },
      boxShadow: {
        sm: 'var(--ds-shadow-sm)',
        md: 'var(--ds-shadow-md)',
        lg: 'var(--ds-shadow-lg)',
      },
      maxWidth: {
        container: 'var(--ds-container)',
      },
      transitionDuration: {
        fast: 'var(--ds-duration-fast)',
        base: 'var(--ds-duration-base)',
      },
    },
  },
  plugins: [],
};
