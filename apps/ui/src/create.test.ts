import { flushSync, mount, unmount } from 'svelte';
import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import type { Format, Post } from './lib/api.ts';
import { Draft } from './lib/draft.svelte.ts';
import Editor from './lib/Editor.svelte';
import Reuse from './lib/Reuse.svelte';
import Snippets from './lib/Snippets.svelte';
import PostSearch from './lib/PostSearch.svelte';
import DuplicateHint from './lib/DuplicateHint.svelte';
import { attach, posts } from './lib/posts.svelte.ts';
import { app } from './lib/state.svelte.ts';
import Targets from './lib/Targets.svelte';

const format = (platform: Format['platform'], name: string): Format => ({
	platform, platform_name: name, name: 'Post', format: 'post', shown: true, comment: 300, comments: 3, media: 'none',
	pictures: 1, largest: null, fetches: 'nothing', topic: false, audience: false, cover: false, repo: false, text: 300, title: null, count: 'units', needs_text: true
});
const account = (key: string) => ({ key, name: key, problem: null, ends_at: null, renew_idle: false });
const components: object[] = [];
const request = vi.fn();
let draft: Draft;

beforeEach(() => {
	HTMLDialogElement.prototype.showModal ??= function () { this.open = true; };
	HTMLDialogElement.prototype.close = function () { this.open = false; this.dispatchEvent(new Event('close')); };
	vi.stubGlobal('fetch', request.mockReset());
	posts.rules = {
		publishers: ['linkedin', 'x'], connected: ['linkedin', 'x'], formats: [format('linkedin', 'LinkedIn'), format('x', 'X')],
		accounts: { linkedin: account('company') }, destinations: { x: [account('studio'), account('personal')] },
		only_here: false, daily_limit: 5, files: { folder: '', problems: [] }
	};
	draft = new Draft();
	components.push(mount(Editor, { target: document.body, props: { draft } }));
	flushSync();
});

afterEach(() => {
	for (const component of components.splice(0)) void unmount(component);
	draft.open(null);
	app.setBrand('');
	posts.rules = null;
	posts.list = [];
	document.body.innerHTML = '';
	vi.unstubAllGlobals();
	vi.clearAllMocks();
});

function press(name: string) {
	[...document.querySelectorAll('button')].find((b) => b.textContent?.trim().startsWith(name))!.click();
	flushSync();
}

function pick(label: string, key: string) {
	const input = document.querySelector<HTMLSelectElement>(`select[aria-label="${label}"]`)!;
	input.value = key;
	input.dispatchEvent(new Event('change', { bubbles: true }));
	flushSync();
}

test('choose the account before writing, without creating an empty post', () => {
	draft.pick('x');
	flushSync();
	pick('Account for the X post', 'personal');
	draft.pick('linkedin');
	draft.pick('x');
	expect(draft.dirty).toBe(false);
	expect(draft.versions).toHaveLength(0);
	expect(request).not.toHaveBeenCalled();
	draft.edit({ text: 'One idea' });
	expect(draft.version?.account).toBe('personal');
});

test('a brand picked once chooses its accounts, and a post that mixes two brands says so', async () => {
	posts.rules = { ...posts.rules!, brands: { company: 'Studio', studio: 'Studio', personal: 'Me' } };
	request.mockImplementation(async (_: string, init: RequestInit) => {
		const versions = JSON.parse(String(init.body)).versions.map((v: object, i: number) => ({ ...draft.shown!, ...v, id: i + 1 }));
		return Response.json({ id: 1, revision: request.mock.calls.length, author: null, created_at: '', updated_at: '', versions });
	});
	components.push(mount(Targets, { target: document.body, props: { draft } }));
	draft.become('Me');
	expect(request).not.toHaveBeenCalled();
	draft.pick('x');
	draft.edit({ text: 'One idea' });
	expect(draft.version?.account).toBe('personal');
	// This brand has nothing on LinkedIn, and the only account there is another brand's.
	draft.pick('linkedin');
	draft.edit({ text: 'One idea' });
	flushSync();
	expect(draft.brand).toBe('Me');
	expect(document.body.textContent).toContain('This account belongs to Studio, not Me.');
	draft.become('Studio');
	flushSync();
	expect(document.body.textContent).not.toContain('This account belongs to');
	await vi.waitFor(() => expect(draft.dirty || draft.saving).toBe(false));
	expect(JSON.parse(request.mock.calls.at(-1)![1].body).versions.map((v: { account: string }) => v.account)).toEqual(['studio', 'company']);

	const next = new Draft();
	next.pick('x');
	expect(next.accountKey(next.format!)).toBe('studio');
	const own = new Draft({ platform: 'x', key: 'personal' });
	own.pick('x');
	expect([own.brand, own.accountKey(own.format!)]).toEqual(['Me', 'personal']);
	own.become('Studio');
	expect(own.accountKey(own.format!)).toBe('studio');
});

test('what is already out and a second account of the same brand stay where they are', () => {
	posts.rules = { ...posts.rules!, brands: { studio: 'Studio', personal: 'Studio', company: 'Me' } };
	const post = draftPost();
	post.versions = [{ ...post.versions[0]!, status: 'sent', sent_at: '2030-01-01T10:00:00Z' }, { ...post.versions[0]!, id: 6, platform: 'x', account: 'personal' }];
	draft.open(post);
	expect(draft.brand, 'what is still to go out decides').toBe('Studio');
	draft.become('Studio');
	expect(draft.versions.map((v) => v.account)).toEqual(['company', 'personal']);
	expect(draft.dirty).toBe(false);
	expect(request).not.toHaveBeenCalled();
});

test('a post with two brands is reopened for the one that was picked last', () => {
	posts.rules = { ...posts.rules!, brands: { company: 'Studio', personal: 'Me' } };
	const post = draftPost();
	post.versions.push({ ...post.versions[0]!, id: 6, platform: 'x', account: 'personal' });
	draft.open(post);
	expect(draft.brand).toBe('Studio');
	app.setBrand('Me');
	draft.open(post);
	expect([draft.brand, ...draft.versions.map((v) => draft.stray(v))]).toEqual(['Me', 'Studio', '']);
});

test('preselected platforms share writing until customised, then stay independent', () => {
	press('Add platforms');
	document.querySelector<HTMLInputElement>('[aria-label="Add the X post"]')!.click();
	flushSync();
	pick('Account for the new X post', 'studio');
	press('Add selected');
	expect(draft.dirty).toBe(false);
	expect(draft.versions).toHaveLength(0);
	draft.edit({ text: 'One' });
	draft.edit({ text: 'One idea' });
	draft.comment(0, 'Follow-up');
	flushSync();
	expect(draft.versions.map((v) => [v.account, v.text, v.comments])).toEqual([
		['company', 'One idea', ['Follow-up']], ['studio', 'One idea', ['Follow-up']]
	]);
	press('Customise separately');
	draft.pick('x');
	draft.edit({ text: 'Short' });
	draft.comment(0, 'Update');
	expect(draft.versions.map((v) => [v.text, v.comments])).toEqual([['One idea', ['Follow-up']], ['Short', ['Update']]]);
	// Even a stale Add platforms dialog cannot overwrite an existing draft.
	draft.add([posts.formats('linkedin')[0]!], draft.version!, {});
	expect(draft.versions[0]?.text).toBe('One idea');
});

test('choosing the next saved slot only changes the matching date field', () => {
	const day = (new Date(2039, 2, 12).getDay() + 6) % 7;
	posts.rules = { ...posts.rules!, posting_times: { company: [{ day, at: '15:30' }] } };
	const post: Post = {
		id: 1, revision: 1, author: null, created_at: '', updated_at: '',
		versions: [{ ...draft.shown!, id: 1, text: 'One' }, { ...draft.shown!, id: 2, platform: 'x', account: 'studio', text: 'Two' }]
	};
	draft.open(post);
	components.push(mount(Targets, { target: document.body, props: { draft, day: '2039-03-12' } }));
	flushSync();
	const shared = document.querySelector<HTMLInputElement>('[aria-label="Shared posting time"]')!;
	const initial = shared.value;
	press('Use next slot');
	expect(document.querySelector<HTMLInputElement>('[aria-label="When the LinkedIn post goes out"]')!.value).toBe('2039-03-12T15:30');
	expect(shared.value).toBe(initial);
	expect(request).not.toHaveBeenCalled();
	expect(draft.dirty).toBe(false);
	expect(draft.versions.every((v) => !v.approved && v.due_at === null)).toBe(true);
});

function draftPost(): Post {
	return {
		id: 12, revision: 4, author: null, created_at: '', updated_at: '',
		versions: [{ ...draft.shown!, account: 'company', id: 5, text: 'Studio update' }]
	};
}

test('reuse submits only the reviewed source and selected account keys', async () => {
	posts.rules = { ...posts.rules!, destinations: { linkedin: [account('company'), account('personal')] } };
	draft.open(draftPost());
	const oncreated = vi.fn();
	components.push(mount(Reuse, { target: document.body, props: { draft, oncreated } }));
	flushSync();
	press('Reuse post');
	document.querySelectorAll<HTMLInputElement>('dialog[open] input[type=checkbox]')[1]!.click();
	flushSync();
	request.mockResolvedValueOnce(Response.json([{ id: 80 }, { id: 81 }]));
	press('Create 2 drafts');
	await vi.waitFor(() => expect(oncreated).toHaveBeenCalledWith([{ id: 80 }, { id: 81 }]));
	expect(request.mock.calls[0]![0]).toBe('/api/reuse_post');
	expect(JSON.parse(request.mock.calls[0]![1].body)).toEqual({ version_id: 5, revision: 4, accounts: ['company', 'personal'], copies: 1 });
});

test('snippets stay on the chosen account and append as an unsaved edit', async () => {
	draft.open(draftPost());
	components.push(mount(Snippets, { target: document.body, props: { draft } }));
	request.mockResolvedValueOnce(Response.json([
		{ name: 'Signoff', text: 'More soon', platform: 'linkedin', account: 'company' },
		{ name: 'Other', text: 'Personal copy', platform: 'linkedin', account: 'personal' }
	]));
	flushSync();
	press('Snippets');
	await vi.waitFor(() => expect(document.body.textContent).toContain('More soon'));
	expect(document.body.textContent).not.toContain('Personal copy');
	press('Signoff');
	expect(draft.version?.text).toBe('Studio update\n\nMore soon');
	expect(draft.dirty).toBe(true);
});

test('search includes published posts and shows a separate outcome for each destination', async () => {
	const post = draftPost();
	post.versions.push({ ...post.versions[0]!, id: 6, platform: 'x', account: 'studio', status: 'sent' });
	request.mockResolvedValueOnce(Response.json([post]));
	components.push(mount(PostSearch, { target: document.body, props: { current: null, account: '' } }));
	flushSync();
	const field = document.querySelector<HTMLInputElement>('input[type=search]')!;
	field.value = 'Studio';
	field.dispatchEvent(new Event('input', { bubbles: true }));
	flushSync();
	await vi.waitFor(() => expect(document.body.textContent).toContain('Published'));
	expect(document.querySelectorAll('a[href*="post=12"]')).toHaveLength(2);
	expect(request.mock.calls[0]![0]).toContain('/api/library?query=Studio');
});

test('duplicate advice excludes the current version and never sends the post', async () => {
	const version = draftPost().versions[0]!;
	request.mockResolvedValueOnce(Response.json({ matches: [{ similarity: 'similar', post_id: 23, status: 'sent' }] }));
	components.push(mount(DuplicateHint, { target: document.body, props: { version, account: 'company' } }));
	flushSync();
	await vi.waitFor(() => expect(document.body.textContent).toContain('Similar text'), { timeout: 2500 });
	expect(JSON.parse(request.mock.calls[0]![1].body)).toEqual({ platform: 'linkedin', account: 'company', version_id: 5, text: 'Studio update' });
	expect(request).toHaveBeenCalledTimes(1);
});

test('X remains a draft when copying replies separately for Buffer', () => {
	posts.rules = { ...posts.rules!, destinations: {}, connected: [] };
	const writeText = vi.fn().mockResolvedValue(undefined);
	vi.stubGlobal('navigator', { clipboard: { writeText } });
	draft.pick('x');
	draft.edit({ text: 'Main', comments: ['A follow-up'] });
	components.push(mount(Targets, { target: document.body, props: { draft } }));
	flushSync();
	press('Copy reply 1');
	expect(writeText).toHaveBeenCalledWith('A follow-up');
	expect(request).not.toHaveBeenCalled();
	expect(draft.version?.status).toBe('draft');
});

function choose(...files: [name: string, type: string][]) {
	for (const [name] of files) request.mockResolvedValueOnce(Response.json({ file: name }));
	give(...files);
}
/** The first one arrives only when the answer is called. */
async function chooseSlowly(...files: [name: string, type: string][]) {
	let arrive: (() => void) | undefined;
	request.mockImplementationOnce(() => new Promise((done) => { arrive = () => done(Response.json({ file: files[0]![0] })); }));
	for (const [name] of files.slice(1)) request.mockResolvedValueOnce(Response.json({ file: name }));
	give(...files);
	await vi.waitFor(() => expect(arrive).toBeTruthy());
	return arrive!;
}
function give(...files: [name: string, type: string, size?: number][]) {
	const input = document.querySelector<HTMLInputElement>('input[type=file]')!;
	const value = files.map(([name, type, size = 1]) => Object.defineProperty(new File(['x'], name, { type }), 'size', { value: size }));
	Object.defineProperty(input, 'files', { configurable: true, value });
	input.dispatchEvent(new Event('change', { bubbles: true }));
}
function describePicture(label: string, text: string) {
	const input = [...document.querySelectorAll('label')].find((l) => l.textContent === label)!.nextElementSibling as HTMLInputElement;
	input.value = text;
	input.dispatchEvent(new Event('input', { bubbles: true }));
	flushSync();
}
const click = (label: string) => {
	document.querySelector<HTMLButtonElement>(`button[aria-label="${label}"]`)!.click();
	flushSync();
};

test('pictures keep their order and descriptions, and a platform takes as many as it can', async () => {
	posts.rules!.formats[0] = { ...format('linkedin', 'LinkedIn'), media: 'picture', pictures: 2 };
	posts.rules!.formats[1] = { ...format('x', 'X'), media: 'picture' };
	posts.rules = { ...posts.rules! };
	draft.pick('linkedin');
	flushSync();
	choose(['a.jpg', 'image/jpeg'], ['b.png', 'image/png'], ['c.png', 'image/png']);
	await vi.waitFor(() => expect(document.body.textContent).toContain('LinkedIn takes 2 pictures'));
	describePicture('Description of picture 2', 'A bridge');
	document.querySelector<HTMLButtonElement>('button[aria-label="Move picture 2 up"]')!.focus();
	click('Move picture 2 up');
	expect(draft.version).toMatchObject({ media: 'b.png', alt: 'A bridge', more_pictures: [{ media: 'a.jpg' }] });
	await vi.waitFor(() => expect((document.activeElement as HTMLInputElement).value, 'the keyboard stays with it').toBe('A bridge'));

	draft.pick('x');
	flushSync();
	expect(draft.shown).toMatchObject({ media: 'b.png', alt: 'A bridge', more_pictures: [] });
	draft.pick('linkedin');
	flushSync();
	click('Remove picture 1');
	expect(draft.version).toMatchObject({ media: 'a.jpg', alt: '', more_pictures: [] });
	document.querySelector<HTMLButtonElement>('button[aria-label="Remove the picture"]')!.focus();
	click('Remove the picture');
	await vi.waitFor(() => expect(document.activeElement?.textContent?.trim(), 'the keyboard goes on from here').toBe('Add a picture'));
});

test('a file stays with the platform it was added on, and never brings a deleted one back', async () => {
	posts.rules = { ...posts.rules!, formats: [{ ...format('linkedin', 'LinkedIn'), media: 'picture', pictures: 4 }, { ...format('youtube', 'YouTube'), media: 'needs_video', cover: true }] };
	draft.edit({ text: 'Hello' });
	flushSync();
	let arrive = await chooseSlowly(['a.jpg', 'image/jpeg'], ['b.png', 'image/png']);
	draft.pick('youtube');
	flushSync();
	arrive();
	await vi.waitFor(() => expect(draft.versions[0]).toMatchObject({ platform: 'linkedin', media: 'a.jpg', more_pictures: [{ media: 'b.png' }] }));
	expect([draft.platform, draft.versions.length]).toEqual(['youtube', 1]);
	expect(document.querySelector('[role=alert]')).toBeNull();

	draft.pick('linkedin');
	flushSync();
	arrive = await chooseSlowly(['c.png', 'image/png']);
	await draft.remove(draft.versions[0]!);
	flushSync();
	arrive();
	await vi.waitFor(() => { flushSync(); expect(document.body.textContent).toContain('Add a picture'); });
	expect(draft.versions).toHaveLength(0);
});

test('nothing goes out while a file is still on its way into the post', async () => {
	posts.rules!.formats[0] = { ...format('linkedin', 'LinkedIn'), media: 'picture' };
	posts.rules = { ...posts.rules! };
	draft.open(draftPost());
	components.push(mount(Targets, { target: document.body, props: { draft } }));
	flushSync();
	const names = ['Schedule', 'Post the LinkedIn post now'];
	const off = () => [...document.querySelectorAll('button')].filter((b) => names.includes(b.getAttribute('aria-label') ?? b.textContent!.trim())).map((b) => b.disabled);
	expect(off()).toEqual([false, false]);
	const arrive = await chooseSlowly(['a.jpg', 'image/jpeg']);
	flushSync();
	expect(off()).toEqual([true, true]);
	arrive();
	await vi.waitFor(() => { flushSync(); expect(off()).toEqual([false, false]); });
	expect(draft.version?.media).toBe('a.jpg');
});

test('after a thumbnail was not chosen, the next picture is not taken for one', async () => {
	posts.rules = { ...posts.rules!, formats: [{ ...format('youtube', 'YouTube'), media: 'needs_video', cover: true }] };
	draft.pick('youtube');
	draft.edit({ media: 'clip.mp4' });
	flushSync();
	press('Add a thumbnail');
	const pasted = new Event('paste', { bubbles: true, cancelable: true });
	Object.assign(pasted, { clipboardData: { types: ['Files'], files: [new File(['x'], 'shot.png', { type: 'image/png' })] } });
	document.querySelector('textarea')!.dispatchEvent(pasted);
	await vi.waitFor(() => expect(document.body.textContent).toContain('Add a video here.'));
	expect(draft.version).toMatchObject({ media: 'clip.mp4', cover: null });
});

test('platforms written together share pictures only where both take them, each with its own file', () => {
	const picture = { media: 'picture', pictures: 4 } as const;
	posts.rules = { ...posts.rules!, formats: [
		{ ...format('linkedin', 'LinkedIn'), ...picture }, { ...format('x', 'X'), ...picture, largest: 10 },
		{ ...format('youtube', 'YouTube'), media: 'needs_video' }, { ...format('threads', 'Threads'), fetches: 'pictures' }
	] };
	const on = (platform: string) => draft.versions.find((v) => v.platform === platform)!;
	const pictures = (platform: string) => [on(platform).media, on(platform).alt, on(platform).more_pictures];
	draft.add(['x', 'youtube', 'threads'].map((platform) => posts.format({ platform, format: 'post' })!), draft.shown!, {});
	draft.edit({ text: 'Hello', ...attach([{ media: 'a.jpg' }]) });
	expect(draft.versions.map((v) => [v.platform, v.text, v.media])).toEqual([['linkedin', 'Hello', 'a.jpg'], ['x', 'Hello', 'a.jpg'], ['youtube', 'Hello', null], ['threads', 'Hello', null]]);

	draft.pick('youtube');
	draft.edit(attach([{ media: 'clip.mp4' }]));
	draft.pick('threads');
	draft.edit({ image_url: 'https://example.com/a.jpg' });
	draft.edit({ alt: 'From the web' });
	expect(pictures('linkedin')).toEqual(['a.jpg', '', []]);

	// Saving gave X a smaller copy, and what is written there now still goes to LinkedIn.
	on('x').media = 'smaller.jpg';
	draft.pick('x');
	draft.edit(attach([{ media: 'b.jpg' }, { media: 'smaller.jpg', alt: 'A bridge' }]));
	expect(pictures('x')).toEqual(['b.jpg', '', [{ media: 'smaller.jpg', alt: 'A bridge' }]]);
	expect(pictures('linkedin')).toEqual(['b.jpg', '', [{ media: 'a.jpg', alt: 'A bridge' }]]);
	expect([on('youtube').media, on('threads').alt]).toEqual(['clip.mp4', 'From the web']);
});

test('a comment that a platform cannot take still shows, so that it can go', () => {
	const post = draftPost();
	post.versions = [{ ...post.versions[0]!, platform: 'youtube', comments: ['', 'From version 0.6', '', 'One more'] }];
	posts.rules = { ...posts.rules!, formats: [{ ...format('youtube', 'YouTube'), media: 'needs_video', comments: 0, comment: 0 }] };
	draft.open(post);
	flushSync();
	expect(document.body.textContent).toContain('Davandi can’t add comments on YouTube');
	const fields = document.querySelectorAll<HTMLTextAreaElement>('textarea[data-comment]');
	expect([...fields].map((c) => c.value)).toEqual(['', 'From version 0.6', '', 'One more']);
	for (const at of [3, 1]) {
		fields[at]!.value = '';
		fields[at]!.dispatchEvent(new Event('input', { bubbles: true }));
	}
	flushSync();
	expect(document.querySelector('textarea[data-comment]')).toBeNull();
});

test('a pasted screenshot joins the post, and pasted text stays text', async () => {
	posts.rules!.formats[0] = { ...format('linkedin', 'LinkedIn'), media: 'picture', pictures: 4 };
	posts.rules = { ...posts.rules! };
	flushSync();
	const paste = (types: string[]) => {
		const event = new Event('paste', { bubbles: true, cancelable: true });
		Object.assign(event, { clipboardData: { types, files: [new File(['x'], 'shot.png', { type: 'image/png' })] } });
		document.querySelector('textarea')!.dispatchEvent(event);
		return event.defaultPrevented;
	};
	expect(paste(['text/plain', 'Files'])).toBe(false);
	expect(request).not.toHaveBeenCalled();
	request.mockResolvedValueOnce(Response.json({ file: 'shot.png' }));
	expect(paste(['Files'])).toBe(true);
	await vi.waitFor(() => expect(draft.version?.media).toBe('shot.png'));
});

test('a video asks who can see it, and takes a picture only as its thumbnail', async () => {
	posts.rules = { ...posts.rules!, formats: [{ ...format('youtube', 'YouTube'), media: 'needs_video', audience: true, cover: true }] };
	draft.pick('youtube');
	flushSync();
	choose(['wrong.png', 'image/png']);
	request.mockReset();
	await vi.waitFor(() => expect(document.body.textContent).toContain('Add a video here.'));
	give(['film.mp4', 'video/mp4', 2 ** 30 + 1]);
	await vi.waitFor(() => expect(document.body.textContent).toContain('That video is over 1 GB.'));
	expect(request, 'it is not sent for nothing').not.toHaveBeenCalled();
	expect(draft.version).toBeUndefined();
	choose(['clip.mp4', 'video/mp4']);
	await vi.waitFor(() => expect(draft.version?.media).toBe('clip.mp4'));
	flushSync();
	press('Unlisted');
	expect(draft.version!.made_for_kids, 'nobody answers this for the user').toBeNull();
	expect(document.querySelectorAll('[aria-label="Made for children"] [aria-pressed="true"]')).toHaveLength(0);
	press('No');
	press('Add a thumbnail');
	await vi.waitFor(() => expect(document.querySelector('input[aria-label="Choose a thumbnail"]')).toBeTruthy());
	choose(['cover.png', 'image/png']);
	await vi.waitFor(() => expect(draft.version?.cover).toBe('cover.png'));
	expect(draft.version).toMatchObject({ media: 'clip.mp4', visibility: 'unlisted', made_for_kids: false });
});

test('a platform with a lower limit gets a smaller copy, and the others keep the picture', async () => {
	posts.rules!.formats[0] = { ...format('linkedin', 'LinkedIn'), media: 'picture', pictures: 4 };
	posts.rules!.formats[1] = { ...format('x', 'X'), media: 'picture', pictures: 4, largest: 10 };
	posts.rules = { ...posts.rules! };
	const drawn: number[][] = [];
	vi.stubGlobal('createImageBitmap', async () => ({ width: 4_000, height: 1_000 }));
	vi.stubGlobal('OffscreenCanvas', class {
		constructor(...size: number[]) { drawn.push(size); }
		getContext() { return { fillRect() {}, drawImage() {} }; }
		async convertToBlob({ quality }: { quality: number }) { return new Blob(['x'.repeat(quality > 0.8 ? 11 : 9)]); }
	});
	const saved: Post[] = [];
	let copies = 0;
	request.mockImplementation(async (url: string, init?: RequestInit) => {
		if (url.startsWith('/api/media/')) return { ok: true, blob: async () => new Blob(['x'.repeat(url.endsWith('small.jpg') ? 10 : 20)]) };
		if (url === '/api/media') return Response.json({ file: `copy-${++copies}.jpg` });
		saved.push(JSON.parse(init!.body as string));
		return Response.json({ ...saved.at(-1), id: 1, revision: saved.length, created_at: '2026-12-31T00:00:00Z', author: null });
	});
	draft.pick('linkedin');
	draft.edit({ media: 'big.jpg', alt: 'A bridge', more_pictures: [{ media: 'small.jpg' }] });
	draft.add([posts.format({ platform: 'x', format: 'post' })!], draft.version!, {});
	await draft.save();
	const [first, second] = saved.at(-1)!.versions;
	expect(first).toMatchObject({ platform: 'linkedin', media: 'big.jpg', more_pictures: [{ media: 'small.jpg' }] });
	expect(second).toMatchObject({ platform: 'x', media: 'copy-1.jpg', alt: 'A bridge', more_pictures: [{ media: 'small.jpg' }] });
	expect(drawn).toEqual([[2_000, 500]]);

	// The copy is made once, however often the draft is saved.
	draft.edit({ text: 'One more word' });
	await draft.save();
	expect(copies).toBe(1);
});
