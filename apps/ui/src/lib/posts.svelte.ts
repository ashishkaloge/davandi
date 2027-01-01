import { api, type Format, type Picture, type Post, type PostingRules, type Version, type Written } from './api.ts';
import { PLATFORMS, type PlatformId } from './places.ts';
import { app, message } from './state.svelte.ts';

const EVERY = 5_000;

/** The queue as Davandi has it. Agents write into it too, so the pages that show it keep looking. */
export class Posts {
	list = $state.raw<Post[]>([]);
	rules = $state.raw<PostingRules | null>(null);
	error = $state('');

	/** Reads now and every few seconds. Answers with how to stop. */
	watch() {
		let timer: ReturnType<typeof setTimeout>;
		let stopped = false;
		const tick = async () => {
			await this.read();
			if (!stopped) timer = setTimeout(tick, EVERY);
		};
		void tick();
		return () => {
			stopped = true;
			clearTimeout(timer);
		};
	}

	async read() {
		try {
			[this.rules, this.list] = await Promise.all([api.posting(), api.posts()]);
			this.error = '';
		} catch (e) {
			this.error = message(e);
		}
	}

	formats(platform: PlatformId) {
		return this.rules?.formats.filter((f) => f.platform === platform) ?? [];
	}
	format(w: { platform: string; format: string }): Format | undefined {
		return this.rules?.formats.find((f) => f.platform === w.platform && f.format === w.format);
	}
	connected(platform: PlatformId) {
		return this.rules?.connected.includes(platform) ?? false;
	}
	accounts(platform: PlatformId) {
		const single = this.rules?.accounts[platform];
		return this.rules?.destinations?.[platform] ?? (single ? [single] : []);
	}
	get readyAccounts() {
		return (this.rules?.publishers ?? []).flatMap((platform) =>
			this.accounts(platform)
				.filter((a) => a.key && this.destination(platform, null, a.key) === 'Ready')
				.map((a) => ({ platform, value: a.key, label: PLATFORMS[platform].label + ' · ' + a.name })));
	}
	account(v: Pick<Written, 'platform' | 'account'>) {
		const choices = this.accounts(v.platform);
		return v.account ? choices.find((a) => a.key === v.account) : choices.length === 1 ? choices[0] : undefined;
	}
	/** What the user called the brand of an account. Empty without one. */
	brand(account = '') {
		return this.rules?.brands?.[account] ?? '';
	}
	get brands() {
		return [...new Set(Object.values(this.rules?.brands ?? {}))].sort((a, b) => a.localeCompare(b));
	}
	accountOf(brand: string, platform: PlatformId) {
		return brand ? this.accounts(platform).find((a) => this.brand(a.key) === brand)?.key : undefined;
	}
	/** Preview-only platforms and accounts needing attention stay available for writing. */
	destination(platform: PlatformId, at?: string | null, key?: string) {
		if (!this.rules?.publishers?.includes(platform)) return 'Draft only';
		const account = this.account({ platform, account: key });
		if (!account) return this.accounts(platform).length ? 'Choose account' : 'Connect';
		if (!account.key || account.problem || !this.connected(platform)) return 'Reconnect';
		if (account.ends_at && !account.renew_idle && Date.parse(account.ends_at) <= (at ? Date.parse(at) : app.now)) return 'Reconnect';
		return 'Ready';
	}
	/** `LinkedIn post`, `Instagram story` */
	name(w: { platform: string; format: string }) {
		const f = this.format(w);
		return f ? `${f.platform_name} ${f.name.toLowerCase()}` : '';
	}
}
export const posts = new Posts();

/** Missing or stale assignments must never widen an account filter. */
export const forAccount = (list: Post[], account: string) => account
	? list.map((post) => ({ ...post, versions: post.versions.filter((v) => v.account === account) }))
	: list;

export const waiting = (list: Post[]) =>
	list
		.flatMap((post) => post.versions.filter((v) => v.status === 'waiting').map((version) => ({ post, version })))
		.sort((a, b) => (a.version.due_at ?? '').localeCompare(b.version.due_at ?? '') || a.version.id - b.version.id);

export const isOut = (v: Version) => !!v.sent_at || v.status === 'sent' || v.status === 'partly' || v.status === 'sending';
export const isVideo = (file: string | null) => !!file && /\.(mp4|mov)$/.test(file);
export const mediaUrl = (file: string) => `/api/media/${encodeURIComponent(file)}`;
/** Whether a file on this computer can go out in a format. */
export const takes = (f: Format, file: string) =>
	f.media === 'needs_either' || (isVideo(file) ? f.media === 'needs_video' : f.fetches === 'nothing' && (f.media === 'picture' || f.media === 'needs_picture'));
/** The pictures of a post in order, or its one video. */
export const attached = (v: Pick<Written, 'media' | 'alt' | 'more_pictures'>): Picture[] =>
	v.media ? [{ media: v.media, alt: v.alt }, ...(v.more_pictures ?? [])] : [];
/** The other way round, for a draft. */
export const attach = ([first, ...more_pictures]: Picture[]) => ({ media: first?.media ?? null, alt: first?.alt ?? '', more_pictures });
export const VISIBLE = [
	{ value: 'private', label: 'Private', note: 'Only you can see the video.' },
	{ value: 'unlisted', label: 'Unlisted', note: 'Anyone with the link can see the video.' },
	{ value: 'public', label: 'Public', note: 'Everyone can see the video.' }
] as const;
/** What a list shows for a post: its first words, wherever it has some. */
export const firstWords = (w: Pick<Written, 'title' | 'text'>[]) => {
	const v = w.find((v) => v.title.trim() || v.text.trim());
	return v ? v.title.trim() || v.text.trim().split('\n')[0]! : 'Nothing written yet';
};
