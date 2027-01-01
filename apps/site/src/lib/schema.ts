import { version } from '../../../../libs/ui/package.json';
import { BASE, ORIGIN, REPO } from './address.ts';
import type { Page } from './site.ts';

/**
 * What search engines and AI tools read beside the page, as schema.org JSON-LD. It only repeats what the page says.
 * There is no rating in it, because Davandi has none.
 */
export interface Question {
	q: string;
	a: string;
}

const HOME = `${ORIGIN}${BASE}/`;
const AUTHOR = { '@type': 'Person', '@id': `${HOME}#author`, name: 'Ashish Kaloge', url: 'https://github.com/ashishkaloge' };
const LICENCE = 'https://www.gnu.org/licenses/agpl-3.0.html';

const url = (page: Page) => ORIGIN + BASE + page.path;

const app = () => ({
	'@type': 'SoftwareApplication',
	'@id': `${HOME}#app`,
	name: 'Davandi',
	url: HOME,
	description: 'Free, open source social media scheduler for the Mac. An AI agent or you write the posts, you approve them, and they go out from your own computer.',
	applicationCategory: 'BusinessApplication',
	operatingSystem: 'macOS',
	softwareVersion: version,
	isAccessibleForFree: true,
	offers: { '@type': 'Offer', price: '0', priceCurrency: 'USD' },
	license: LICENCE,
	author: { '@id': AUTHOR['@id'] },
	sameAs: [REPO],
	featureList: [
		'Posts to LinkedIn profiles and Pages, Threads, X, Bluesky, Facebook Pages, Instagram and YouTube',
		'MCP server for Claude Code, Codex and other AI agents',
		'Approval of each post by its exact text, account and time',
		'Calendar, posting times and drafts for several accounts and brands',
		'Keeps GitHub views and clones beyond 14 days'
	]
});

const source = () => ({
	'@type': 'SoftwareSourceCode',
	'@id': `${HOME}#source`,
	name: 'Davandi',
	codeRepository: REPO,
	programmingLanguage: ['Rust', 'TypeScript', 'Svelte'],
	license: LICENCE,
	author: { '@id': AUTHOR['@id'] },
	targetProduct: { '@id': `${HOME}#app` }
});

const crumbs = (page: Page) => ({
	'@type': 'BreadcrumbList',
	itemListElement: [
		{ '@type': 'ListItem', position: 1, name: 'Davandi', item: HOME },
		{ '@type': 'ListItem', position: 2, name: page.name, item: url(page) }
	]
});

const article = (page: Page) => ({
	'@type': 'Article',
	'@id': `${url(page)}#article`,
	headline: page.heading,
	description: page.description,
	mainEntityOfPage: url(page),
	image: `${ORIGIN}${BASE}/share.png`,
	dateModified: page.updated,
	inLanguage: 'en',
	author: AUTHOR,
	publisher: { '@id': AUTHOR['@id'] },
	about: { '@id': `${HOME}#app` }
});

const faq = (questions: Question[]) => ({
	'@type': 'FAQPage',
	mainEntity: questions.map(({ q, a }) => ({ '@type': 'Question', name: q, acceptedAnswer: { '@type': 'Answer', text: a } }))
});

/** The whole tag. A `<` in a text could end the tag early, so none is left in it. */
export function jsonLd(page: Page, questions: Question[] = []) {
	const graph: object[] =
		page.path === '/'
			? [{ '@type': 'WebSite', '@id': `${HOME}#site`, name: 'Davandi', url: HOME, inLanguage: 'en', author: { '@id': AUTHOR['@id'] } }, AUTHOR, app(), source()]
			: [crumbs(page), ...(page.article ? [article(page)] : [])];
	if (questions.length) graph.push(faq(questions));
	const json = JSON.stringify({ '@context': 'https://schema.org', '@graph': graph }).replaceAll('<', '\\u003c');
	return `<script type="application/ld+json">${json}</script>`;
}
