import type { ReactNode } from 'react'

type CardProps = {
  children: ReactNode
  className?: string
}

export function Card({ children, className = '' }: CardProps) {
  return (
    <section
      className={`rounded-2xl border border-line bg-panel p-5 shadow-[0_10px_30px_-18px_rgba(20,36,28,0.35)] ${className}`}
    >
      {children}
    </section>
  )
}
