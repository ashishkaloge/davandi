import { api, type GoogleClient, type RepoRow, type Status } from './api';

/** Up to four weeks are drawn day by day, and longer ranges week by week. */
export const DAILY_UP_TO = 4;
export const RANGES = [
	{ value: 2, label: 'Last 14 days' },
	{ value: 4, label: 'Last 4 weeks' },
	{ value: 13, label: 'Last 13 weeks' },
	{ value: 26, label: 'Last 26 weeks' },
	{ value: 52, label: 'Last 52 weeks' }
];
/** Not connected, reading for the first time, or with numbers to show */
export type Stage = 'off' | 'first' | 'on';
export type Theme = 'system' | 'light' | 'dark';
export const COLORS = [
	{ value: 'peacock', label: 'Peacock' },
	{ value: 'pomegranate', label: 'Pomegranate' },
	{ value: 'indigo', label: 'Indigo' },
	{ value: 'graphite', label: 'Graphite' }
] as const;
export const FONTS = [
	{ value: 'anek', label: 'Anek' },
	{ value: 'inter', label: 'Inter' },
	{ value: 'instrument', label: 'Instrument' },
	{ value: 'jetbrains', label: 'JetBrains Mono' }
] as const;
export type Color = (typeof COLORS)[number]['value'];
export type Font = (typeof FONTS)[number]['value'];

const versionOf = (s: Status | null) => `${s?.last_sync ?? ''} ${s?.youtube.last_sync ?? ''} ${s?.youtube.connected ?? ''}`;

/** A failed GitHub sync can save some rows without advancing last_sync. */
function reposChanged(before: Status | null, after: Status) {
	if (!before || before.has_key !== after.has_key || before.login !== after.login || before.last_sync !== after.last_sync) return true;
	return !!after.last_error && !after.syncing &&
		(before.syncing || before.last_error !== after.last_error || before.next_sync !== after.next_sync);
}

/** What this browser remembers. Empty while the app is being built, where there's no browser. */
const saved = (key: string) => (typeof localStorage === 'undefined' ? null : localStorage.getItem(key));

/** Shared by every page. Only settings of this browser are kept in it; numbers stay in Davandi. */
class App {
	status = $state<Status | null>(null);
	/** Refresh account health when a system dialog changes access, using the existing status poll. */
	keychainVersion = $derived(this.status?.keychain_checking ? 'checking'
		: this.status?.keychain_blocked?.map((item) => item.id).join(',') ?? '');
	/** Set while Davandi itself can't be reached. */
	offline = $state('');
	repos = $state<RepoRow[]>([]);
	private polling?: Promise<void>;
	/** null until the reader picks a range */
	picked = $state<number | null>(null);
	theme = $state<Theme>('system');
	color = $state<Color>('peacock');
	font = $state<Font>('anek');
	now = $state(Date.now());
	/** The brand picked last in Create */
	brand = $state(saved('brand') ?? '');
	/** The box for a new GitHub key, which any page can open. */
	addingKey = $state(false);
	/** The menu that slides over the page on a phone. */
	menuOpen = $state(false);
	/** Show labels beside the desktop icons. The phone drawer always shows labels. */
	sidebarOpen = $state(saved('sidebar') !== 'closed');

	/** Days at first, so that a new Davandi isn't one bar in an empty chart. Weeks once there's a past. */
	get weeks() {
		if (this.picked) return this.picked;
		const since = this.status?.traffic_since;
		return since && Date.now() - Date.parse(since) > 28 * 86_400_000 ? 13 : 2;
	}

	/** Whether a platform has numbers to show. One that can't be reached yet counts as if it had. */
	get github(): Stage {
		const s = this.status;
		if (!s || this.repos.length || (s.has_key && s.last_sync)) return 'on';
		return s.has_key ? 'first' : 'off';
	}
	get youtube(): Stage {
		const y = this.status?.youtube;
		return !y?.connected ? 'off' : y.last_sync || y.signed_out ? 'on' : 'first';
	}

	/** Something is connected, so there is something to update. */
	get connected() {
		return !!this.status && (this.status.has_key || this.status.youtube.connected);
	}

	/** Don't give an agent a missing path or one from an earlier dashboard session. */
	get agentSetup() {
		return !this.offline && this.status?.program?.trim() ? this.status : null;
	}

	/** Pages read this inside an effect, so that they load again after each sync. */
	get version() {
		return versionOf(this.status);
	}

	start() {
		const weeks = Number(saved('weeks'));
		if (RANGES.some((r) => r.value === weeks)) this.picked = weeks;
		const theme = saved('theme');
		if (theme === 'light' || theme === 'dark') this.setTheme(theme);
		const color = COLORS.find((c) => c.value === saved('color'));
		if (color) this.setColor(color.value);
		const font = FONTS.find((f) => f.value === saved('font'));
		if (font) this.setFont(font.value);

		let timer: ReturnType<typeof setTimeout>;
		let stopped = false;
		const tick = async () => {
			await (this.polling ?? this.poll());
			if (!stopped) timer = setTimeout(tick, this.status?.syncing ? 2_000 : 20_000);
		};
		void tick();
		return () => {
			stopped = true;
			clearTimeout(timer);
		};
	}

	async poll() {
		// A settings change needs a fresh status even if a timer was already reading the old one.
		if (this.polling) await this.polling;
		this.polling ??= this.readStatus().finally(() => { this.polling = undefined; });
		return this.polling;
	}

	private async readStatus() {
		try {
			const status = await api.status();
			// Publish both together. Once status is set, even an empty list is up to date.
			if (reposChanged(this.status, status)) this.repos = await api.repos();
			this.status = status;
			this.offline = '';
		} catch (e) {
			this.offline = message(e);
		}
		this.now = Date.now();
	}

	async refresh() {
		if (!this.status || this.status.syncing) return;
		this.status.syncing = true;
		try {
			await api.refresh();
			// Give it a moment to begin, so the next look doesn't see it as finished.
			await new Promise((r) => setTimeout(r, 400));
		} finally {
			while ((await this.poll(), this.status?.syncing && !this.offline)) {
				await new Promise((r) => setTimeout(r, 1_500));
			}
		}
	}

	/** Goes to Google. Without a client, it signs in again with the one already saved. */
	async signInToYouTube(client: GoogleClient | null = null) {
		location.href = (await api.signInToGoogle(client)).url;
	}

	async pin(repo: RepoRow, pinned: boolean) {
		repo.pinned = pinned;
		try {
			await api.pin(repo.name, pinned);
		} catch (e) {
			repo.pinned = !pinned;
			this.offline = message(e);
		}
	}

	setWeeks(weeks: number) {
		this.picked = weeks;
		localStorage.setItem('weeks', String(weeks));
	}

	toggleSidebar() {
		this.sidebarOpen = !this.sidebarOpen;
		localStorage.setItem('sidebar', this.sidebarOpen ? 'open' : 'closed');
	}

	setBrand(brand: string) {
		this.brand = brand;
		localStorage.setItem('brand', brand);
	}

	setColor(color: Color) {
		this.color = color;
		document.documentElement.dataset.color = color;
		localStorage.setItem('color', color);
	}

	setFont(font: Font) {
		this.font = font;
		document.documentElement.dataset.font = font;
		localStorage.setItem('font', font);
	}

	setTheme(theme: Theme) {
		this.theme = theme;
		if (theme === 'system') {
			delete document.documentElement.dataset.theme;
			localStorage.removeItem('theme');
		} else {
			document.documentElement.dataset.theme = theme;
			localStorage.setItem('theme', theme);
		}
	}
}

export const app = new App();
export const message = (e: unknown) => (e instanceof Error ? e.message : String(e));
