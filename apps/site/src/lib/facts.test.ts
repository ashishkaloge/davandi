import { expect, test } from 'vitest';
import tools from '../../../../apps/api/src/mcp.rs?raw';
import { PLATFORMS, TOOLS, TOOL_COUNT } from './facts.ts';

const FOLDER = '../../../../libs/posting/src/platforms/';
const modules = import.meta.glob<string>('../../../../libs/posting/src/platforms/*.rs', { query: '?raw', import: 'default', eager: true });
const source = (id = '') => modules[`${FOLDER}${id}.rs`] ?? '';
const number = (code: string, name: string) => Number((code.match(new RegExp(`\\b${name}: ([\\d_]+)`))?.[1] ?? '0').replaceAll('_', ''));

test('the site lists every platform that Davandi posts to', () => {
	const ids = [...source('mod').matchAll(/&(\w+)::PLATFORM\b/g)].map((m) => m[1]);
	const posting = ids.filter((id) => source(id).includes('publisher: Some('));
	expect(PLATFORMS.map((p) => p.id).sort()).toEqual(posting.sort());
});

test.each(PLATFORMS)('$name has the limits of its module', (p) => {
	const code = source(p.id).split('\nstruct ')[0] ?? '';
	expect(p.text).toBe(number(code, 'text'));
	expect(p.pictures).toBe(number(code, 'pictures'));
	if (p.pictures) expect(p.picture).toBe(`Up to ${p.pictures}`);
	expect(p.picture.includes('public web address')).toBe(/Fetches::(Pictures|Jpegs)/.test(code));
	expect(p.video === 'No').toBe(!code.includes('Media::NeedsVideo'));
	// "Everywhere except YouTube, a post can carry up to three comments of your own."
	expect(number(code, 'comments')).toBe(p.id === 'youtube' ? 0 : 3);
});

test('the site lists every tool of the agent connection', () => {
	const names = [...tools.matchAll(/#\[tool\([\s\S]*?\)\]\s*(?:pub )?(?:async )?fn (\w+)/g)].map((m) => m[1]);
	expect(TOOLS.flatMap((group) => group.tools).sort()).toEqual(names.sort());
	expect(TOOL_COUNT).toBe(names.length);
});
