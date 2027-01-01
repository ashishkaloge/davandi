/** How long a text is to each platform. Davandi counts the same way in `libs/posting/src/formats.rs`, and both are held to `lengths.json`. */
import type { Format } from './api.ts';

const seen = new Intl.Segmenter('en', { granularity: 'grapheme' });
const graphemes = (text: string) => Array.from(seen.segment(text), (s) => s.segment);
const EMOJI = /[\u{1F000}-\u{1FAFF}\u2600-\u27BF\u2B00-\u2BFF\uFE0F]/u;
const bytes = new TextEncoder();
/** What X counts as one. Everything else is two. */
const NARROW = /[\u0000-\u10FF\u2000-\u200D\u2010-\u201F\u2032-\u2037]/u;
const LINK = 23;

/** The web addresses in a text. The point or bracket after one belongs to the sentence. */
const links = /https?:\/\/[\p{L}\p{N}]\S*?(?=[.,;:!?)\]"']*(?:\s|$))/gu;

export const COUNT: Record<Format['count'], (text: string) => number> = {
	units: (text) => text.length,
	seen: (text) => graphemes(text).length,
	emoji_bytes: (text) => graphemes(text).reduce((n, g) => n + (EMOJI.test(g) ? bytes.encode(g).length : [...g].length), 0),
	weighted: (text) => {
		const found = text.match(links)?.length ?? 0;
		const rest = graphemes(text.replace(links, ''));
		return rest.reduce((n, g) => n + (EMOJI.test(g) ? 2 : [...g].reduce((m, c) => m + (NARROW.test(c) ? 1 : 2), 0)), found * LINK);
	},
	bytes: (text) => bytes.encode(text).length
};
