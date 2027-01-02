import type { Component } from 'svelte';
import { render } from 'svelte/server';
import { describe, expect, test } from 'vitest';
import workflow from '../../../../.github/workflows/pages.yml?raw';
import readme from '../../../../README.md?raw';
import { GET as llms } from '../routes/llms.txt/+server.ts';
import { TOOL_COUNT } from './facts.ts';
import { AT_A_GLANCE, OPEN_SOURCE, WITH_BUFFER, WITH_POSTIZ } from './rivals.ts';
import { PAGES } from './site.ts';

const files = import.meta.glob<{ default: Component }>('../routes/**/+page.svelte', { eager: true });
const drawn = PAGES.map((page) => {
	const file = files[`../routes${page.path}+page.svelte`];
	if (!file) throw new Error(`${page.path} has no page`);
	const { head, body } = render(file.default);
	return { ...page, head, body, text: body.replace(/<!--.*?-->|<[^>]+>/g, ' ').replace(/\s+/g, ' ') };
});

test('every page is in the list that the menu and the sitemap come from', () => {
	const paths = Object.keys(files).map((file) => file.slice('../routes'.length, -'+page.svelte'.length));
	expect(paths.filter((path) => path !== '/404/').sort()).toEqual(PAGES.map((p) => p.path).sort());
});

test('no two pages share a title, a heading or a description', () => {
	for (const part of ['title', 'heading', 'description'] as const) expect(new Set(PAGES.map((p) => p[part])).size).toBe(PAGES.length);
});

test('the Homebrew instructions install and run the same formula in every guide', async () => {
	const install = 'brew install ashishkaloge/tap/davandi';
	for (const guide of [readme, drawn.find((page) => page.path === '/')?.text]) {
		expect(guide?.replace(/\s+/g, ' ')).toContain(`${install} davandi`);
		expect(guide).toContain('brew upgrade ashishkaloge/tap/davandi');
	}
	expect(await llms().text()).toContain(install);
});

describe.each(drawn)('$path', (page) => {
	test('has one heading, and a title and description that fit in a search result', () => {
		expect(page.body.match(/<h1[\s>]/g)).toHaveLength(1);
		expect(page.title.length).toBeLessThanOrEqual(60);
		expect(page.description.length).toBeGreaterThan(70);
		expect(page.description.length).toBeLessThanOrEqual(160);
		expect(page.head).toContain(`<link rel="canonical" href="https://ashishkaloge.github.io/davandi${page.path}"/>`);
	});

	test('uses the public page and image URLs in link previews', () => {
		expect(page.head).toContain(`<meta property="og:url" content="https://ashishkaloge.github.io/davandi${page.path}"/>`);
		expect(page.head).toContain('<meta property="og:image" content="https://ashishkaloge.github.io/davandi/share.png"/>');
	});

	test('says to search engines only what a visitor reads', () => {
		const data = JSON.parse(page.head.match(/<script type="application\/ld\+json">(.*?)<\/script>/)?.[1] ?? '');
		const plain = page.text.replaceAll('&lt;', '<').replaceAll('&amp;', '&').replaceAll('&quot;', '"');
		for (const part of data['@graph']) {
			expect(part).not.toHaveProperty('aggregateRating');
			for (const { name, acceptedAnswer } of part.mainEntity ?? []) {
				expect(plain).toContain(name);
				expect(plain).toContain(acceptedAnswer.text);
			}
		}
	});

	// Davandi can't keep these promises, or nobody could check them.
	test.each([
		/never leaves? your (computer|mac)/i,
		/(completely|100%|totally) free/i,
		/unlimited/i,
		/autopilot|while you sleep|24\/7/i,
		/number one|#1|\bthe (best|first|only) (free|open|local|social|app|tool|scheduler|MCP|Mac|alternative)\b/i,
		/trusted by|official partner|award/i,
		/GDPR|bank-level|military-grade/i,
		/never retries/i,
		/download now|one.click/i,
		/—|–(?!\d)/
	])('doesn’t say %s', (phrase) => {
		expect(page.text.match(phrase)?.[0]).toBeUndefined();
	});
});

test('the number of agent tools is right where it stands as text', () => {
	for (const page of PAGES) for (const [, n] of page.description.matchAll(/(\d+) tools/g)) expect(Number(n)).toBe(TOOL_COUNT);
});

test.each([AT_A_GLANCE, WITH_BUFFER, WITH_POSTIZ, OPEN_SOURCE])('$caption: every row has a cell for each product', ({ columns, rows }) => {
	for (const row of rows) expect(row.cells).toHaveLength(columns.length);
});

test('search engines find the key that the website workflow sends them', () => {
	const keys = import.meta.glob<string>('../../static/*.txt', { query: '?raw', import: 'default', eager: true });
	const key = workflow.match(/KEY: (\w+)/)?.[1];
	expect(keys).toEqual({ [`../../static/${key}.txt`]: key });
});
