// Site-wide settings. Fill in the donation links when the accounts exist:
// an empty url shows the option as "Coming soon".
export const SITE = {
  name: 'Oper',
  tagline: 'Send anything, instantly.',
  description:
    'Peer-to-peer chat & file transfer between your own devices. No server, no account, no shared folders.',
  repo: 'https://github.com/CHELVYN01/oper',
  releases: 'https://github.com/CHELVYN01/oper/releases',
  author: 'CHELVYN01',
  authorUrl: 'https://github.com/CHELVYN01',
  version: '0.1.0',
};

export const DONATE = [
  { name: 'GitHub Sponsors', note: 'Monthly or one-time, worldwide', url: '' },
  { name: 'Ko-fi', note: 'Buy me a coffee — PayPal & cards', url: '' },
  { name: 'Saweria', note: 'Indonesia — QRIS, e-wallet, bank', url: '' },
];

/** Prefix a site path with the deploy base (`/` on Vercel). */
export const url = (path = '') =>
  `${import.meta.env.BASE_URL.replace(/\/$/, '')}/${path.replace(/^\//, '')}`;
