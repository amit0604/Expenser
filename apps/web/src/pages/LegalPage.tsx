import { Link } from '@tanstack/react-router'

type LegalKind = 'privacy' | 'terms' | 'security'

const copy: Record<
  LegalKind,
  { title: string; updated: string; sections: { heading: string; body: string }[] }
> = {
  privacy: {
    title: 'Privacy Policy',
    updated: 'December 2026',
    sections: [
      {
        heading: 'What we store',
        body: 'Expenser stores household financial records you enter or import: accounts, transactions, budgets, goals, and encrypted bank connection tokens when you link a provider. Personal accounts stay private to their owner unless shared with the household.',
      },
      {
        heading: 'How we use data',
        body: 'Data is used only to operate your household workspace — balances, reports, imports, and bank sync. We do not sell personal or financial data.',
      },
      {
        heading: 'Security',
        body: 'Passwords are hashed with Argon2id. Bank tokens and TOTP secrets are encrypted with AES-GCM. Sessions use HttpOnly cookies with CSRF protection on mutating requests.',
      },
      {
        heading: 'Contact',
        body: 'For privacy questions about a self-hosted deployment, contact the household owner who operates the server.',
      },
    ],
  },
  terms: {
    title: 'Terms of Use',
    updated: 'December 2026',
    sections: [
      {
        heading: 'Service',
        body: 'Expenser is a household finance application. Public signup (when enabled) creates a new household workspace for your family. You are responsible for the accuracy of records you enter and for safeguarding your login credentials.',
      },
      {
        heading: 'Acceptable use',
        body: 'Do not attempt to access another household’s data, abuse rate limits, or interfere with the service. Bank linking is subject to the aggregator’s terms (for example Salt Edge) in addition to these terms.',
      },
      {
        heading: 'No financial advice',
        body: 'Safe to Spend and similar estimates are informational only. They are not a guarantee or professional financial advice.',
      },
    ],
  },
  security: {
    title: 'Security Summary',
    updated: 'December 2026',
    sections: [
      {
        heading: 'Authentication',
        body: 'Email and password login with optional TOTP and recovery codes. Password resets use single-use, expiring tokens. Session inventory lets you revoke other devices.',
      },
      {
        heading: 'Authorization',
        body: 'Every authenticated request is scoped to your household membership. Cross-household UUID references are rejected. Database RLS policies are available for defense in depth.',
      },
      {
        heading: 'Transport & cookies',
        body: 'Production deployments require HTTPS origins and Secure cookies. Mutating API calls require a matching Origin and CSRF double-submit token.',
      },
    ],
  },
}

export function LegalPage({ kind }: { kind: LegalKind }) {
  const page = copy[kind]

  return (
    <div className="min-h-screen bg-canvas px-4 py-12">
      <div className="mx-auto w-full max-w-2xl">
        <Link to="/" className="text-sm font-medium text-growth hover:underline">
          ← Back to Expenser
        </Link>
        <h1 className="mt-6 font-display text-3xl font-semibold text-ink">{page.title}</h1>
        <p className="mt-2 text-sm text-muted">Last updated {page.updated}</p>
        <div className="mt-8 space-y-6">
          {page.sections.map((section) => (
            <section
              key={section.heading}
              className="rounded-2xl border border-line bg-panel p-5 shadow-sm"
            >
              <h2 className="font-display text-lg font-semibold text-ink">{section.heading}</h2>
              <p className="mt-2 text-sm leading-relaxed text-muted">{section.body}</p>
            </section>
          ))}
        </div>
        <p className="mt-8 text-center text-xs text-muted">
          <Link to="/privacy" className="hover:text-ink">
            Privacy
          </Link>
          {' · '}
          <Link to="/terms" className="hover:text-ink">
            Terms
          </Link>
          {' · '}
          <Link to="/security" className="hover:text-ink">
            Security
          </Link>
        </p>
      </div>
    </div>
  )
}
