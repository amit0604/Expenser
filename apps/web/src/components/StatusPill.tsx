import type { ReactNode } from 'react'

type Tone = 'ok' | 'warn' | 'error' | 'neutral'

const toneClasses: Record<Tone, { pill: string; dot: string }> = {
  ok: {
    pill: 'border-growth/25 bg-growth/10 text-growth-deep',
    dot: 'bg-growth',
  },
  warn: {
    pill: 'border-warning/25 bg-warning/10 text-warning',
    dot: 'bg-warning',
  },
  error: {
    pill: 'border-danger/25 bg-danger/10 text-danger',
    dot: 'bg-danger',
  },
  neutral: {
    pill: 'border-line bg-canvas-deep text-muted',
    dot: 'bg-muted',
  },
}

type StatusPillProps = {
  tone: Tone
  children: ReactNode
}

export function StatusPill({ tone, children }: StatusPillProps) {
  const classes = toneClasses[tone]

  return (
    <span
      className={`inline-flex items-center gap-2 rounded-full border px-2.5 py-1 text-xs font-medium ${classes.pill}`}
    >
      <span className={`h-1.5 w-1.5 rounded-full ${classes.dot}`} />
      {children}
    </span>
  )
}
