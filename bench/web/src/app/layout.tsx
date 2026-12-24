import type { ReactNode } from 'react';
import '@fontsource/figtree/400.css';
import '@fontsource/figtree/500.css';
import '@fontsource/figtree/600.css';
import '@fontsource/figtree/700.css';
// The canvas's own tokens and stylesheet (`scripts/sync.py`), then what the Run bar adds in the same terms.
import '../generated/tokens.css';
import '../generated/style.css';
import './run.css';

export const metadata = { title: 'Sid Bench leaderboard' };

export default function RootLayout({ children }: { children: ReactNode }) {
  return (
    <html lang="en">
      <body>{children}</body>
    </html>
  );
}
