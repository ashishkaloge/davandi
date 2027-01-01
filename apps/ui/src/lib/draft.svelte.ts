import { SvelteSet } from 'svelte/reactivity';
import { api, ChangedError, type Format, type Picture, type Post, type Version, type Written } from './api.ts';
import { fitting } from './pictures.ts';
import type { PlatformId } from './places.ts';
import { attach, attached, isOut, isVideo, posts, takes } from './posts.svelte.ts';
import { app, message } from './state.svelte.ts';

const PAUSE = 600;
/** A cover may be this big everywhere. */
const MAX_COVER = 2_000_000;
const WRITTEN = [
	'account', 'platform', 'format', 'title', 'text', 'comments', 'repo', 'tag', 'media', 'alt', 'more_pictures', 'cover', 'visibility', 'made_for_kids', 'topic', 'image_url'
] as const;
/** What platforms that are written together always have in common. Pictures only where both take them. */
const SHARED = ['text', 'comments'] as const;
const keyOf = (w: { platform: string; format: string }) => `${w.platform} ${w.format}`;

/** The post in the editor. It saves itself shortly after each change, like a note. */
export class Draft {
	constructor(private initial?: { platform: PlatformId; key: string }) {}
	id = $state<number | null>(null);
	author = $state<string | null>(null);
	versions = $state<Version[]>([]);
	platform = $state<PlatformId>('linkedin');
	/** The format last looked at on each platform */
	private picked = $state<Partial<Record<PlatformId, string>>>({});
	private accounts = $state<Record<string, string>>({});
	private chosen = $state<string>();
	/** Only formats picked together before writing share text and pictures. Reopened drafts are always independent. */
	shared = $state.raw<Format[]>([]);
	saving = $state(false);
	/** A picture or a video is on its way into this post. */
	adding = $state(false);
	error = $state('');
	/** An agent changed the same post meanwhile. The writer decides which one stays. */
	clash = $state(false);

	private revision = 0;
	get savedRevision() {
		return this.revision;
	}
	private unsaved = new SvelteSet<string>();
	/** A confirmation is for this edit, even while its autosave is in flight. */
	private editNumber = 0;
	private timer?: ReturnType<typeof setTimeout>;
	private turn: Promise<unknown> = Promise.resolve();

	get dirty() {
		return this.unsaved.size > 0;
	}

	get format(): Format | undefined {
		const all = posts.formats(this.platform);
		const wanted = this.picked[this.platform] ?? this.versions.find((v) => v.platform === this.platform)?.format;
		const offered = all.filter((f) => f.shown);
		// A video that is already in the post opens a platform on what takes one.
		const media = this.versions.find((v) => v.media)?.media;
		return all.find((f) => f.format === wanted) ?? offered.find((f) => media && takes(f, media)) ?? offered[0] ?? all[0];
	}
	/** This platform's own version, once there is one */
	get version(): Version | undefined {
		const f = this.format;
		return f && this.versions.find((v) => keyOf(v) === keyOf(f));
	}
	/** What the editor and the preview show. Before a platform has its own version, that's what was written for another one. */
	get shown(): Version | undefined {
		return this.version ?? (this.format && this.carry(this.format));
	}
	get locked() {
		return !!this.version && isOut(this.version);
	}

	/** The brand this post is for: the one picked for it, the one of its accounts, or for a new post the one picked last. */
	get brand() {
		if (this.chosen !== undefined) return this.chosen;
		if (this.versions.length) {
			const brands = (of: Version[]) => of.map(this.brandOf).filter(Boolean);
			// What can still go out comes first, because it's what the brand is asked for.
			const left = brands(this.versions.filter((v) => !isOut(v)));
			const all = left.length ? left : brands(this.versions);
			return all.includes(app.brand) ? app.brand : all[0] ?? '';
		}
		return posts.brand(this.initial?.key) || (posts.brands.includes(app.brand) ? app.brand : '');
	}
	private brandOf = (v: Version) => posts.brand(posts.account(v)?.key);
	/** The other brand, when a version would go out from the account of one. */
	stray(v: Version) {
		const brand = this.brandOf(v);
		return this.brand && brand !== this.brand ? brand : '';
	}
	/** What isn't out yet moves to the brand's own account, on each platform where it has one. */
	become(brand: string) {
		this.initial = undefined;
		this.accounts = {};
		this.chosen = brand;
		app.setBrand(brand);
		for (const v of this.versions) {
			const key = posts.accountOf(brand, v.platform);
			if (!key || isOut(v) || this.brandOf(v) === brand) continue;
			v.account = key;
			this.unsaved.add(keyOf(v));
		}
		if (!this.dirty) return;
		this.editNumber++;
		void this.save();
	}

	accountKey(f: Format) {
		return this.accounts[keyOf(f)] ?? (this.initial?.platform === f.platform ? this.initial.key : posts.accountOf(this.brand, f.platform) ?? posts.account(f)?.key ?? '');
	}

	private carry(f: Format, from = this.versions.findLast((v) => v.text.trim() || v.media) ?? this.versions.at(-1)): Version {
		const files = from ? attached(from).filter((p) => takes(f, p.media)).slice(0, f.pictures) : [];
		const image_url = f.fetches === 'nothing' ? '' : from?.image_url ?? '';
		return {
			id: 0, platform: f.platform, format: f.format, account: this.accountKey(f),
			title: f.title ? from?.title || '' : '',
			text: f.text ? from?.text ?? '' : '',
			comments: (from?.comments ?? []).slice(0, f.comments),
			repo: '', tag: '', topic: f.topic ? from?.topic ?? '' : '', image_url,
			...attach(files),
			...(image_url && { alt: from?.alt ?? '' }),
			cover: f.cover ? from?.cover ?? null : null,
			visibility: f.audience ? from?.visibility ?? '' : '',
			made_for_kids: f.audience ? from?.made_for_kids ?? null : null,
			status: 'draft', due_at: null, approved: false, approved_in: null, approved_at: null, approved_words: null, problem: null, url: null, sent_at: null, file: null
		};
	}

	pick(platform: PlatformId, format?: string) {
		this.platform = platform;
		if (format) this.picked[platform] = format;
	}

	/** Writing for a platform adds it to the post. */
	edit(patch: Partial<Written>) {
		const f = this.format;
		if (!f || this.locked) return;
		if (!this.versions.length) this.chosen ??= this.brand;
		if (!this.version) this.versions.push(this.carry(f));
		const before = attached(this.version!);
		Object.assign(this.version!, patch);
		if (this.sharing(f)) this.share(f, patch, before);
		this.error = '';
		this.editNumber++;
		this.unsaved.add(keyOf(f));
		clearTimeout(this.timer);
		this.timer = setTimeout(() => void this.save(), PAUSE);
	}
	/** Takes a change over to the platforms written together with this one. `before` is what was attached here. */
	private share(f: Format, patch: Partial<Written>, before: Picture[]) {
		const common = SHARED.filter((k) => k in patch);
		if (!common.length && !('media' in patch)) return;
		for (const target of this.shared) {
			if (keyOf(target) === keyOf(f)) continue;
			const copy = this.versions.find((v) => keyOf(v) === keyOf(target));
			if (copy && (copy.status !== 'draft' || isOut(copy))) continue;
			const now = this.carry(target, this.version);
			if (copy) {
				Object.assign(copy, Object.fromEntries(common.map((k) => [k, now[k]])));
				// Only while it has the same ones, so that a video here takes no picture away there. It
				// keeps its own files, because a platform with a lower limit has smaller copies.
				const [own, same] = [attached(copy), before.filter((p) => takes(target, p.media)).slice(0, target.pictures)];
				if ('media' in patch && own.length === same.length && (own.length || now.media)) {
					const its = new Map(same.map((p, i) => [p.media, own[i]!.media]));
					Object.assign(copy, attach(attached(now).map((p) => ({ ...p, media: its.get(p.media) ?? p.media }))));
				}
			} else this.versions.push(now);
			this.unsaved.add(keyOf(target));
		}
	}
	comment(i: number, text: string) {
		const list = [...(this.shown?.comments ?? [])];
		while (list.length <= i) list.push('');
		list[i] = text;
		this.edit({ comments: list });
	}
	sharing(f: Format) {
		return this.shared.some((target) => keyOf(f) === keyOf(target));
	}

	add(formats: Format[], from: Version, accounts: Record<string, string>) {
		const newOnes = formats.filter((f) => !this.versions.some((v) => keyOf(v) === keyOf(f)));
		for (const f of newOnes) {
			const account = accounts[keyOf(f)];
			if (account !== undefined) this.accounts[keyOf(f)] = account;
		}
		if (!this.versions.length && this.format) {
			this.shared = newOnes.length ? [this.format, ...newOnes] : [];
			return;
		}
		for (const f of newOnes) {
			this.pick(f.platform, f.format);
			this.versions.push(this.carry(f, from));
			this.edit({});
		}
		this.pick(from.platform, from.format);
	}

	chooseAccount(v: Version, key: string) {
		if (isOut(v) || !posts.accounts(v.platform).some((a) => a.key === key)) return;
		this.accounts[keyOf(v)] = key;
		if (!this.versions.some((m) => keyOf(v) === keyOf(m))) return;
		this.pick(v.platform, v.format);
		this.edit({ account: key });
		// Release the old schedule as soon as the destination changes.
		void this.save();
	}

	/** One request at a time, in order. */
	private queue<T>(act: () => Promise<T>): Promise<T | undefined> {
		const next = this.turn.then(async () => {
			this.saving = true;
			try {
				const done = await act();
				this.error = '';
				return done;
			} catch (e) {
				if (e instanceof ChangedError) {
					this.shared = [];
					if (this.dirty) {
						this.error = '';
						this.clash = true;
					} else {
						this.error = 'The post or account changed. Review it again before continuing.';
						await posts.read();
					}
				} else this.error = message(e);
			} finally {
				this.saving = false;
				this.follow(posts.list);
			}
		});
		this.turn = next;
		return next;
	}

	/** A failed write needs an explicit retry, even if a link was clicked mid-save. */
	async canLeave() {
		await this.turn;
		if (this.dirty && this.error) return false;
		return this.save();
	}

	/** A failed save or more typing while it was in flight keeps the editor open. */
	async save(): Promise<boolean> {
		clearTimeout(this.timer);
		if (this.clash) return false;
		if (!this.dirty && !this.saving) return true;
		const saved = await this.queue(async () => {
			if (this.clash) return false;
			if (!this.dirty) return true;
			const keys = [...this.unsaved];
			const written = this.versions.filter((v) => keys.includes(keyOf(v))).map(only);
			this.unsaved.clear();
			try {
				const fit = await Promise.all(written.map(small));
				this.take(this.id === null ? await api.newPost(fit) : await api.savePost(this.id, this.revision, fit));
				return true;
			} catch (e) {
				clearTimeout(this.timer);
				for (const k of keys) this.unsaved.add(k);
				throw e;
			}
		});
		return !!saved && !this.dirty;
	}

	/** Takes over what Davandi answered, and never what is still being typed. */
	private take(post: Post) {
		this.id = post.id;
		this.author = post.author;
		this.revision = post.revision;
		this.versions = post.versions.map((v) => {
			const mine = this.unsaved.has(keyOf(v)) && this.versions.find((m) => keyOf(m) === keyOf(v));
			return mine ? { ...v, ...only(mine) } : v;
		}).concat(this.versions.filter((m) => this.unsaved.has(keyOf(m)) && !post.versions.some((v) => keyOf(v) === keyOf(m))));
		posts.list = [post, ...posts.list.filter((p) => p.id !== post.id)];
	}

	/** After each look at the queue: an agent may have changed it, or it may have gone out. */
	follow(list: Post[]) {
		const now = this.id !== null && list.find((p) => p.id === this.id);
		if (now && now.revision > this.revision && !this.dirty && !this.saving) {
			this.editNumber++;
			this.shared = [];
			this.take(now);
		}
		// Going out changes a version's status without a new revision, since nobody wrote anything.
		else if (now && now.revision === this.revision && !this.saving) {
			for (const v of this.versions) {
				const { status, problem, url, sent_at } = now.versions.find((n) => n.id === v.id) ?? v;
				if (v.status !== status) Object.assign(v, { status, problem, url, sent_at });
			}
		}
	}

	open(post: Post | null, platform?: PlatformId, format?: string) {
		clearTimeout(this.timer);
		this.editNumber++;
		this.unsaved.clear();
		this.clash = false;
		this.error = '';
		this.picked = {};
		this.accounts = {};
		this.chosen = undefined;
		this.shared = [];
		this.id = null;
		this.author = null;
		this.revision = 0;
		this.versions = [];
		if (post) {
			this.take(post);
			this.platform = platform ?? post.versions[0]?.platform ?? this.platform;
		} else if (platform) this.platform = platform;
		if (format) this.picked[this.platform] = format;
	}

	/** Settles a clash. */
	async settle(keep: 'mine' | 'theirs') {
		await posts.read();
		if (posts.error) {
			this.error = posts.error;
			return;
		}
		const now = posts.list.find((p) => p.id === this.id);
		if (keep === 'theirs') return this.open(now ?? null, this.platform);
		if (!now) {
			this.error = 'This post is unavailable. Copy your changes before leaving.';
			return;
		}
		this.clash = false;
		this.editNumber++;
		this.revision = now.revision;
		await this.save();
	}

	/** What waits can be more or less after this, and the menu counts it. */
	private async change(act: () => Promise<Post>, reviewed = this.editNumber) {
		if (!(await this.save())) return false;
		return !!(await this.queue(async () => {
			if (this.editNumber !== reviewed) throw new ChangedError();
			this.take(await act());
			this.shared = [];
			this.editNumber++;
			void app.poll();
			return true;
		}));
	}

	/** Resolve IDs after saving, but capture the account when it was shown to the user. */
	private idOf(v: Version, account?: string) {
		const id = this.versions.find((m) => keyOf(m) === keyOf(v))?.id;
		if (!id || (account !== undefined && account !== this.account(v))) throw new ChangedError();
		return id;
	}
	private account = (v: Version) => posts.account(v)?.key ?? '';

	prepareSend(v: Version, at: string | null = null) {
		const reviewed = this.editNumber;
		const account = this.account(v);
		return () => this.change(() => api.schedule(this.idOf(v, account), at, this.revision, account), reviewed);
	}

	schedule = (v: Version, at: string | null) => this.prepareSend(v, at)();
	unschedule = (v: Version) => this.change(() => api.unschedule(this.idOf(v)));
	approve(v: Version) {
		const account = this.account(v);
		return this.change(() => api.approve(this.idOf(v, account), this.revision, account));
	}
	scheduleSelected(items: { version: Version; at: string }[]) {
		const targets = items.map(({ version, at }) => ({ version, at, account: this.account(version) }));
		return this.change(() => api.scheduleSelected(this.id!, this.revision,
			targets.map(({ version, at, account }) => ({ version: this.idOf(version, account), at, account }))));
	}

	async remove(v: Version) {
		this.shared = [];
		this.editNumber++;
		if (!v.id) {
			await this.turn;
			v = this.versions.find((m) => keyOf(m) === keyOf(v)) ?? v;
		}
		if (!v.id) {
			this.unsaved.delete(keyOf(v));
			this.versions = this.versions.filter((m) => m !== v);
			return;
		}
		await this.queue(async () => {
			const left = await api.deleteVersion(v.id);
			this.unsaved.delete(keyOf(v));
			this.versions = this.versions.filter((m) => keyOf(m) !== keyOf(v));
			if (left) this.take(left);
			else {
				posts.list = posts.list.filter((p) => p.id !== this.id);
				this.id = null;
				this.author = null;
				this.revision = 0;
			}
			void app.poll();
		});
	}
}

const only = (v: Version): Written => Object.fromEntries(WRITTEN.map((k) => [k, v[k]])) as unknown as Written;

/** Gives a platform with a low limit a smaller copy of each picture. */
async function small(w: Written): Promise<Written> {
	const cover = w.cover && (await fitting(w.cover, MAX_COVER));
	const most = posts.format(w)?.largest;
	if (!most || isVideo(w.media)) return { ...w, cover };
	const files = attached(w).map(async (p) => ({ ...p, media: await fitting(p.media, most) }));
	return { ...w, cover, ...attach(await Promise.all(files)), ...(!w.media && { alt: w.alt }) };
}
