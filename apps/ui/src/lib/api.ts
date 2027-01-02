import type { PlatformId } from './places.ts';

export interface Week {
	/** null when nothing was recorded, which is not the same as zero */
	count: number | null;
	days_recorded: number;
}
export interface TrafficTile {
	last_7_days: Week;
	previous_7_days: Week;
	today_so_far: number | null;
}
export interface TotalTile {
	total: number;
	new_last_7_days: number;
}
export interface WeekPoint {
	from: string;
	to: string;
	views: Week;
	clones: Week;
	still_on_github: boolean;
}
export interface DayPoint {
	day: string;
	views: number | null;
	clones: number | null;
	still_on_github: boolean;
}
export interface CountPoint {
	from: string;
	to: string;
	count: number;
}
export interface Repo {
	name: string;
	description: string | null;
	private: boolean;
	fork: boolean;
	archived: boolean;
	stars: number;
	forks: number;
	pinned: boolean;
	visible: boolean;
	visitors_14d: number | null;
	cloners_14d: number | null;
}
export interface RepoRow extends Repo {
	views_last_7_days: Week;
	clones_last_7_days: Week;
	new_stars_last_7_days: number;
	/** Oldest first, ending with today so far */
	views_per_day_last_14_days: (number | null)[];
}
export interface Referrer {
	referrer: string;
	views: number;
	visitors: number;
}
export type Kind = 'star' | 'fork' | 'commit' | 'issue' | 'release';
export interface Activity {
	repo: string;
	kind: Kind;
	at: string;
	count: number;
	key: string;
	actor: string | null;
	title: string | null;
	state: string | null;
	next_cursor?: string;
}
export interface Problem {
	repo: string;
	part: string;
	message: string;
}
export interface Overview {
	summary: string;
	views: TrafficTile;
	clones: TrafficTile;
	stars: TotalTile;
	forks: TotalTile;
	weeks: WeekPoint[];
	/** The last 28 days, ending with today so far */
	days: DayPoint[];
	repos: RepoRow[];
	visitor_sources_last_14_days: Referrer[];
	traffic_since: string | null;
	recent_activity: Activity[];
}
export interface RepoReport extends Omit<Overview, 'repos'> {
	repo: Repo;
	open_issues: number;
	commits_per_week: CountPoint[];
	stars_by_week: CountPoint[];
	problems: Problem[];
}
export interface ChannelNumbers {
	views: number;
	minutes_watched: number;
	likes: number;
	comments: number;
	shares: number;
	subscribers_gained: number;
	subscribers_lost: number;
}
export interface Stretch extends ChannelNumbers {
	from: string;
	to: string;
}
export interface Period extends ChannelNumbers {
	/** `2026-12-25` or `2026-12`, on YouTube's clock (Pacific time) */
	period: string;
}
export interface Channel {
	id: string;
	title: string;
	/** null when the owner hides it */
	subscribers: number | null;
	total_views: number;
	videos: number;
}
export interface Video {
	id: string;
	title: string;
	published_at: string;
	privacy: string;
	views: number | null;
	likes: number | null;
	comments: number | null;
}
export interface Top {
	name: string;
	title: string | null;
	views: number;
	minutes_watched: number;
}
/** All of it as YouTube reported it. Its rules bar numbers worked out from these. */
export interface YouTube {
	channel: Channel | null;
	last_7_days: Stretch | null;
	previous_7_days: Stretch | null;
	days: Period[];
	months: Period[];
	latest_videos: Video[];
	most_watched_last_28_days: Top[];
	viewers_came_from_last_28_days: Top[];
}
export interface YouTubeStatus {
	connected: boolean;
	channel: Channel | null;
	last_sync: string | null;
	last_error: string | null;
	sign_in_problem: string | null;
	signed_out: boolean;
	deleted_after: string | null;
}
/** What Google puts in the file it gives out. */
export interface GoogleClient {
	client_id: string;
	client_secret: string;
}
export type NoteKind = 'stars' | 'issues' | 'weekly' | 'problems' | 'key_expiry' | 'posts';
export interface Updates {
	/** Whether Davandi looks for a new version once a day */
	on: boolean;
	checked_at: string | null;
	available: {
		version: string;
		current: string;
		/** What changed, on GitHub */
		url: string;
		/** A command only when Davandi can identify the source folder */
		line: string | null;
		then: string;
		skipped: boolean;
	} | null;
}

export interface Status {
	keychain_blocked?: { id: string; label: string }[];
	keychain_checking?: boolean;
	version: string;
	updates: Updates;
	login: string | null;
	has_key: boolean;
	can_save_key: boolean;
	key_expires: string | null;
	last_sync: string | null;
	last_error: string | null;
	traffic_since: string | null;
	next_sync: string | null;
	syncing: boolean;
	/** Posts that wait for the user's yes */
	waiting?: number;
	youtube: YouTubeStatus;
	/** What a platform said when it didn't finish a sign-in for posting */
	post_sign_in_problem?: string | null;
	/** null where Davandi can't start at login */
	starts_at_login: boolean | null;
	program: string;
	data_dir?: string | null;
	isolated_home?: boolean;
	can_notify: boolean;
	notifications: Record<NoteKind, boolean>;
	problems: Problem[];
	data_file: string;
}

export type Media = 'none' | 'picture' | 'needs_picture' | 'needs_video' | 'needs_either';
/** What one platform takes in one format. */
export interface Format {
	platform: PlatformId;
	format: string;
	/** False for one that can't go out from a user's own computer, kept for older drafts */
	shown: boolean;
	/** How the text and the comments are counted. A title is always counted in units. */
	count: 'units' | 'seen' | 'emoji_bytes' | 'weighted' | 'bytes';
	platform_name: string;
	name: string;
	title: number | null;
	text: number;
	needs_text: boolean;
	comments: number;
	comment: number;
	media: Media;
	/** How many pictures can go out together */
	pictures: number;
	/** The largest file in bytes, where that's less than Davandi itself takes */
	largest: number | null;
	/** What the platform gets from a public address by itself. A picture on this computer is no use there. */
	fetches: 'nothing' | 'pictures' | 'jpegs';
	/** Takes one subject beside the text */
	topic: boolean;
	/** Asks who can see it and whether it's made for children */
	audience: boolean;
	/** Takes a picture to stand for the video */
	cover: boolean;
	repo: boolean;
}
export type AgentAccounts = Record<string, Partial<Record<PlatformId, string | string[]>>>;
export interface AccountHealth {
	platform: PlatformId;
	key: string;
	name: string | null;
	ready: boolean;
	keychain_blocked?: boolean;
	paused: boolean;
	problem: string | null;
	ends_at: string | null;
	renew_idle: boolean;
	pending: number;
	scheduled: number;
	next_at: string | null;
	assignments: { profile: string; week: WeeklyUsage | null; engagement: boolean }[];
}
export interface PublishingHealth {
	paused: boolean;
	restricted: boolean;
	accounts: AccountHealth[];
}
export type AgentPolicies = Record<string, { weekly: number | null; engagement: boolean }>;
export interface WeeklyUsage {
	monday: string;
	sunday: string;
	limit: number;
	davandi: number;
	outside: number;
}
/** Local wall time. Monday is 0. */
export interface PostingTime { day: number; at: string }
export interface PostingRules {
	health?: PublishingHealth;
	posting_times?: Record<string, PostingTime[]>;
	/** What the user called the brand of an account, by its key */
	brands?: Record<string, string>;
	agent_policies?: AgentPolicies;
	publishers: PlatformId[];
	formats: Format[];
	/** The platforms that Davandi can really post to */
	connected: PlatformId[];
	destinations?: Partial<Record<PlatformId, Account[]>>;
	agent_accounts?: AgentAccounts | null;
	/** Summary for existing single-account clients */
	accounts: Partial<Record<PlatformId, Account>>;
	/** Whether only a yes given in Davandi counts, and none from an agent's chat */
	only_here: boolean;
	/** null for no limit */
	daily_limit: number | null;
	/** Where the posts are as files, and the ones Davandi can't read */
	files: { folder: string; problems: { file: string; problem: string }[] };
}
/** An account that posts go to. Its login never leaves Davandi. */
export interface Account {
	key: string;
	name: string;
	/** When the platform stops taking the login, unless Davandi renews it */
	ends_at: string | null;
	/** Whether Davandi renews it by itself */
	renew_idle: boolean;
	/** What the platform said when it stopped taking the login */
	problem: string | null;
}
export type Visibility = 'private' | 'unlisted' | 'public';
export interface Picture {
	media: string;
	/** What it shows, for people who can't see it */
	alt?: string;
}
/** What someone wrote for one platform. */
export interface Written {
	topic?: string;
	image_url?: string;
	/** What the first picture shows */
	alt?: string;
	/** The pictures after the first one, in order */
	more_pictures?: Picture[];
	/** The picture that stands for a video */
	cover?: string | null;
	/** Empty until someone chose */
	visibility?: Visibility | '';
	made_for_kids?: boolean | null;
	account?: string;
	platform: PlatformId;
	format: string;
	title: string;
	text: string;
	comments: string[];
	repo: string;
	tag: string;
	media: string | null;
}
export type PostStatus = 'draft' | 'waiting' | 'scheduled' | 'sending' | 'sent' | 'partly' | 'missed' | 'failed';
export interface Version extends Written {
	social_ready?: boolean;
	id: number;
	status: PostStatus;
	/** null on a waiting one that goes out as soon as the user says yes */
	due_at: string | null;
	approved: boolean;
	/** Davandi, or the agent whose chat the yes was given in */
	approved_in: string | null;
	approved_at: string | null;
	/** What the user said there, as the agent passed it on */
	approved_words: string | null;
	problem: string | null;
	url: string | null;
	sent_at: string | null;
	/** Its place in the posts folder */
	file: string | null;
}
export interface Post {
	id: number;
	/** The agent that wrote it, or null for the user */
	author: string | null;
	created_at: string;
	updated_at: string;
	revision: number;
	versions: Version[];
}

/** Someone else, most likely an agent, saved this post since it was read. */
export class ChangedError extends Error {}

export async function call<T>(path: string, init?: RequestInit): Promise<T> {
	let res: Response;
	try {
		res = await fetch(`/api${path}`, init);
	} catch {
		throw new Error("Davandi isn't running. Start it again, and this page will catch up.");
	}
	const text = await res.text();
	const body = text ? JSON.parse(text) : null;
	if (res.status === 409) throw new ChangedError(body?.error);
	if (!res.ok) throw new Error(body?.error ?? `Something went wrong (${res.status}).`);
	return body as T;
}

export const send = (method: string, body?: unknown): RequestInit => ({
	method,
	// The header tells Davandi that this request came from its own page.
	headers: { 'x-davandi': '1', 'content-type': 'application/json' },
	body: body === undefined ? undefined : JSON.stringify(body)
});

const tz = () => -new Date().getTimezoneOffset();
const repoPath = (name: string) => name.split('/').map(encodeURIComponent).join('/');

export const api = {
	status: () => call<Status>('/status'),
	overview: (weeks: number) => call<Overview>(`/overview?weeks=${weeks}&tz=${tz()}`),
	repos: () => call<RepoRow[]>('/repos'),
	repo: (name: string, weeks: number) =>
		call<RepoReport>(`/repos/${repoPath(name)}?weeks=${weeks}&tz=${tz()}`),
	activity: (kind: Kind | '', cursor?: string) => {
		const q = new URLSearchParams({ tz: String(tz()) });
		if (kind) q.set('kind', kind);
		if (cursor) q.set('cursor', cursor);
		return call<Activity[]>(`/activity?${q}`);
	},
	pin: (name: string, pinned: boolean) =>
		call(`/repos/${repoPath(name)}/pin`, send('PUT', { pinned })),
	refresh: () => call('/refresh', send('POST')),
	reviewAccess: (id: string) => call('/keychain/review', send('POST', { id })),
	updates: (change: { on: boolean } | { skip: string }) => call<Updates>('/updates', send('PUT', change)),
	startAtLogin: (on: boolean) => call('/autostart', send('PUT', { on })),
	notify: (kind: NoteKind, on: boolean) => call('/notifications', send('PUT', { kind, on })),
	testNotification: () => call('/notifications/test', send('POST')),
	saveKey: (key: string) => call<{ login: string }>('/key', send('PUT', { key })),
	removeKey: () => call('/key', send('DELETE')),
	youtube: (weeks: number) => call<YouTube>(`/youtube?weeks=${weeks}`),
	/** Without a client, it signs in again with the one already saved. */
	signInToGoogle: (client: GoogleClient | null) => call<{ url: string }>('/youtube/sign-in', send('POST', { client })),
	leaveYouTube: () => call('/youtube', send('DELETE')),
	posting: () => call<PostingRules>('/posting'),
	setPaused: (paused: boolean, account?: AccountHealth) => call<PostingRules>('/posting/pause', send('PUT', account
		? { scope: 'account', platform: account.platform, key: account.key, paused }
		: { scope: 'all', paused })),
	postingWeek: (profile: string, day?: string) =>
		call<WeeklyUsage>(`/posting/week/${encodeURIComponent(profile)}${day ? `?day=${encodeURIComponent(day)}` : ''}`),
	setOutside: (profile: string, week: WeeklyUsage, total: number) =>
		call<WeeklyUsage>(`/posting/week/${encodeURIComponent(profile)}`, send('PUT', { monday: week.monday, previous: week.outside, total })),
	setAgents: (accounts: AgentAccounts | null, policies?: AgentPolicies) => call<PostingRules>('/posting/agents', send('PUT', { restricted: accounts !== null, assignments: accounts ?? {}, policies })),
	setTimes: (account: string, times: PostingTime[]) => call<PostingRules>('/posting/times', send('PUT', { account, times })),
	setBrand: (account: string, brand: string) => call<PostingRules>('/posting/brand', send('PUT', { account, brand })),
	setPosting: (only_here: boolean, daily_limit: number | null) => call<PostingRules>('/posting', send('PUT', { only_here, daily_limit })),
	/** `user` only where the platform wants a name beside the password. */
	connect: (platform: PlatformId, token: string, user?: string, organization?: string) => call(`/accounts/${platform}`, send('PUT', { user, token, organization })),
	/** Answers with the platform's own sign-in page, which leads back here. Without a client it uses the app of `account`, or the one that is already here. */
	signIn: (platform: PlatformId, app: { client?: string; secret?: string; account?: string }) =>
		call<{ url: string }>(`/accounts/${platform}/sign-in`, send('POST', app)),
	disconnect: (platform: PlatformId, key: string) => call(`/accounts/${platform}?account=${encodeURIComponent(key)}`, send('DELETE')),
	posts: () => call<Post[]>('/posts'),
	newPost: (versions: Written[]) => call<Post>('/posts', send('POST', { versions })),
	savePost: (id: number, revision: number, versions: Written[]) => call<Post>(`/posts/${id}`, send('PUT', { revision, versions })),
	/** Without a time it goes out at once. */
	schedule: (version: number, at: string | null, revision: number, account: string) => call<Post>(`/versions/${version}/schedule`, send('PUT', { at, revision, account })),
	scheduleSelected: (postId: number, revision: number, plans: { version: number; at: string; account: string }[]) =>
		call<Post>(`/posts/${postId}/schedule`, send('PUT', { revision, plans })),
	unschedule: (version: number) => call<Post>(`/versions/${version}/schedule`, send('DELETE')),
	approve: (version: number, revision: number, account: string) => call<Post>(`/versions/${version}/approve`, send('POST', { revision, account })),
	/** All of them or none, each as it was seen. Answers with every post. */
	approveAll: (seen: { version: number; revision: number; account: string }[], account?: string) =>
		call<Post[]>('/approve' + (account ? '?account=' + encodeURIComponent(account) : ''), send('POST', seen)),
	deleteVersion: (version: number) => call<Post | null>(`/versions/${version}`, send('DELETE')),
	addMedia: (file: Blob) => call<{ file: string }>('/media', { method: 'POST', headers: { 'x-davandi': '1' }, body: file })
};
