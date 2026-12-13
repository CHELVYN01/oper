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
  version: '0.2.0',
  // Where the one-line installers are fetched from. Served from this repo's `website`
  // branch so it is always under the project's control; switch to the site's own
  // domain once it has one.
  installBase: 'https://raw.githubusercontent.com/CHELVYN01/oper/website/public',
};

/** Direct link to a file of the current release on GitHub. */
export const asset = (file: string) =>
  `${SITE.repo}/releases/download/v${SITE.version}/${file.replaceAll('{v}', SITE.version)}`;

export const DONATE = [
  { name: 'GitHub Sponsors', note: 'Monthly or one-time, worldwide', url: '' },
  { name: 'Ko-fi', note: 'Buy me a coffee — PayPal & cards', url: '' },
  { name: 'Saweria', note: 'Indonesia — QRIS, e-wallet, bank', url: '' },
];

/** Prefix a site path with the deploy base (`/` on Vercel). */
export const url = (path = '') =>
  `${import.meta.env.BASE_URL.replace(/\/$/, '')}/${path.replace(/^\//, '')}`;
