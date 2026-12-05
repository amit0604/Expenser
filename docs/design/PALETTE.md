# Expenser Palette — “Evergreen Fortune”

Expenser should feel calm, private, and prosperous — not like a neon trading app
or a generic blue bank portal. The live UI matches the README screenshots:
**dark forest sidebar + cream canvas + white cards + champagne gold accents.**

## Tokens

| Token | Hex | Use |
|---|---|---|
| `canvas` | `#F7F3EB` | App background (cream) |
| `canvas-deep` | `#EFE8DC` | Soft wells, hover rows |
| `panel` | `#FFFFFF` | Cards, dialogs, inputs |
| `forest` | `#1A2F24` | Sidebar, primary buttons |
| `forest-deep` | `#0F1F18` | Sidebar depth / pressed |
| `forest-soft` | `#243D31` | Active nav on sidebar |
| `ink` | `#14241C` | Primary text on cream |
| `muted` | `#5C7366` | Secondary text, labels |
| `line` | `#D5DDD6` | Borders and dividers |
| `line-strong` | `#B7C4BB` | Stronger separators |
| `growth` | `#1F7A4D` | Positive accent, links |
| `growth-bright` | `#34D399` | Charts / sidebar highlights |
| `growth-deep` | `#16653E` | Emphasized positive text |
| `wealth` | `#B29469` | Champagne-gold accent |
| `wealth-soft` | `#D9B96A` | Gold on dark (active nav) |
| `warning` | `#C4842D` | Warnings, pending |
| `danger` | `#C45B45` | Errors / destructive |

## Chart sequence

1. `#1F7A4D` — growth
2. `#B29469` — champagne gold
3. `#5EEAD4` — soft teal
4. `#C45B45` — terracotta
5. `#5C7366` — sage/muted
6. `#D9B96A` — soft gold

## Rules

- Cream canvas + forest sidebar is the default composition (see `docs/screenshots/`).
- Prefer ink/muted for body copy; reserve gold for accents and active sidebar states.
- Primary filled buttons use `forest` with `canvas` text — not neon emerald.
- Use warm terracotta (`danger`) instead of harsh primary red.
- Display headings use Georgia (`font-display`); UI chrome uses system sans.
- No external font or analytics requests.
- Target WCAG AA contrast for text and interactive states.

## Tailwind theme

Tokens live in `apps/web/src/index.css` (`@theme`). Components use
`bg-canvas`, `bg-forest`, `bg-panel`, `border-line`, `text-ink`, `text-muted`,
`text-growth`, `text-wealth`, `font-display`, etc. Shared control classes are in
`apps/web/src/lib/ui.ts`.
