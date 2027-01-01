import {
	ActivityIcon, BellIcon, BlueskyIcon, CalendarIcon, ChartIcon, CheckIcon, CommentIcon, CreateIcon, FacebookIcon, GitHubIcon, InstagramIcon, LinkedInIcon, LookIcon, OverviewIcon, PlugIcon, ReposIcon, SendIcon, SettingsIcon,
	ThreadsIcon, XIcon, YouTubeIcon
} from '@davandi/ui/icons';

/** Every place in Davandi, once. The sidebar and the page heading both read it from here. */
export const CREATE = { href: '/', label: 'Create', Icon: CreateIcon };
export const SCHEDULE = { href: '/schedule', label: 'Schedule', Icon: CalendarIcon };
export const INBOX = { href: '/inbox', label: 'Inbox', Icon: CommentIcon };
export const ANALYTICS = { href: '/analytics', label: 'Analytics', Icon: ChartIcon };
export const APPROVE = { href: '/approve', label: 'Approve', Icon: CheckIcon };
export const OVERVIEW = { href: '/overview', label: 'Overview', Icon: OverviewIcon };
export const GITHUB = { href: '/github', label: 'GitHub', Icon: GitHubIcon, summary: 'Views, clones, stars and activity.' } as const;
export const YOUTUBE = { href: '/youtube', label: 'YouTube', Icon: YouTubeIcon, summary: 'Views, watch time and subscribers.' } as const;
export const LINKEDIN = { href: '/linkedin', label: 'LinkedIn', Icon: LinkedInIcon } as const;
export const THREADS = { href: '/threads', label: 'Threads', Icon: ThreadsIcon } as const;
export const X = { href: '/x', label: 'X', Icon: XIcon } as const;
export const BLUESKY = { href: '/bluesky', label: 'Bluesky', Icon: BlueskyIcon } as const;
export const INSTAGRAM = { href: '/instagram', label: 'Instagram', Icon: InstagramIcon } as const;
export const FACEBOOK = { href: '/facebook', label: 'Facebook', Icon: FacebookIcon } as const;
/** Every platform a post can go to, in the order of the row on Create. */
export const PLATFORMS = { github: GITHUB, youtube: YOUTUBE, linkedin: LINKEDIN, threads: THREADS, x: X, bluesky: BLUESKY, instagram: INSTAGRAM, facebook: FACEBOOK } as const;
export type PlatformId = keyof typeof PLATFORMS;
/** Where its accounts are connected. YouTube's page is about its numbers first. */
export const connectAt = (platform: PlatformId) => PLATFORMS[platform].href + (platform === 'youtube' ? '?uploads' : '');
export type PlatformPlace = typeof GITHUB | typeof YOUTUBE;
export const IN_GITHUB = [
	{ href: '/repos', label: 'All repos', Icon: ReposIcon },
	{ href: '/activity', label: 'Activity', Icon: ActivityIcon }
];
export const SETTINGS = { href: '/settings', label: 'Settings', Icon: SettingsIcon };
export const IN_SETTINGS = [
	{ href: '/general', label: 'General', Icon: SettingsIcon },
	{ href: '/appearance', label: 'Appearance', Icon: LookIcon },
	{ href: '/posting', label: 'Posting', Icon: SendIcon },
	{ href: '/notifications', label: 'Notifications', Icon: BellIcon },
	{ href: '/mcp', label: 'MCP', Icon: PlugIcon }
];
export const settingsSection = (path: string) => IN_SETTINGS.find((p) => p.href === path);
const ALL = [CREATE, SCHEDULE, APPROVE, INBOX, ANALYTICS, OVERVIEW, GITHUB, ...IN_GITHUB, YOUTUBE, LINKEDIN, THREADS, X, BLUESKY, INSTAGRAM, FACEBOOK, SETTINGS];
export type Place = (typeof ALL)[number];
export const titleOf = (path: string) => ALL.find((p) => p.href === path)?.label;
