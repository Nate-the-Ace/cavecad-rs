// The Bloomington Indiana Grotto page in the user popup (components/account/BigSection.svelte). Everything the page says
// is here, so a new line or link is added in this one file. No browser code: tests/big.check.ts runs it in Node.

/** One button on the page. */
export interface BigLink {
  /** The button's words. */
  readonly label: string;
  /** Where it goes: https only (the desktop and phone apps' open_url refuses anything else). Empty hides the button. */
  readonly url: string;
  /** The one filled button on the page. */
  readonly primary?: boolean;
}

/** The page: title, a short blurb and the buttons, top to bottom under the logo. */
export const BIG = {
  title: 'Bloomington Indiana Grotto',
  // Nathan's wording goes here (the mockup's text until he supplies it).
  blurb:
    'CaveCAD is built in Bloomington with the Bloomington Indiana Grotto (BIG), a chapter of the National Speleological Society. Gifts to the grotto keep CaveCAD in development.',
  links: [
    { label: 'Donate to the grotto', url: 'https://www.bloomingtonindianagrotto.com/pay-dues-one-time-payment/', primary: true },
    { label: 'Grotto website', url: 'https://www.bloomingtonindianagrotto.com/' },
    { label: 'National Speleological Society', url: 'https://caves.org/' },
  ] as readonly BigLink[],
} as const;

/** The links to draw: those with an address, in order. */
export function shownLinks(links: readonly BigLink[]): BigLink[] {
  return links.filter((l) => l.url.trim() !== '');
}
