/**
 * What the pages say about other products. Every line was read on the maker's own page or repository on the day in
 * CHECKED. Read them again before you change that day, and correct a line as soon as someone says it's wrong.
 */
export const CHECKED = '1 January 2027';

export const AT_A_GLANCE = {
	caption: 'Davandi next to Buffer, Postiz and Mixpost',
	first: 'What',
	columns: ['Davandi', 'Buffer, free plan', 'Postiz, self-hosted', 'Mixpost Lite'],
	rows: [
		{ name: 'Price', cells: ['Free', 'Free for 3 channels', 'Free, and you pay for your server', 'Free, and you pay for your server'] },
		{ name: 'Runs on', cells: ['Your Mac', 'Buffer’s servers', 'Your server, with Docker', 'Your server, with PHP or Docker'] },
		{ name: 'When a post is due', cells: ['Your Mac has to be awake', 'Your computer can be off', 'Your computer can be off', 'Your computer can be off'] },
		{
			name: 'Networks',
			cells: ['The 7 above', 'Those 7, and others such as Pinterest and TikTok', '34 by its own count', 'Facebook Pages, X, Mastodon, Bluesky and Pixelfed']
		},
		{ name: 'AI agents', cells: ['MCP server on your Mac', 'Hosted MCP server', 'MCP server on your server', 'Only in the paid editions'] },
		{ name: 'Source code', cells: ['Open, AGPL-3.0', 'The scheduler’s isn’t public', 'Open, AGPL-3.0', 'Open, AGPL-3.0'] }
	]
};

export const WITH_BUFFER = {
	caption: 'Davandi and Buffer side by side',
	first: 'What',
	columns: ['Davandi', 'Buffer, free plan', 'Buffer, paid plans'],
	rows: [
		{ name: 'Price', cells: ['Free', 'Free', 'Essentials is $5 a month per channel billed yearly, or $6 monthly. Team is $10 or $12.'] },
		{ name: 'Accounts', cells: ['No limit from us', '3 channels', 'You pay for each channel, and less from the 11th'] },
		{ name: 'Waiting posts', cells: ['No limit from us on your own. Agents get 5 a day until you change it.', '10 per channel at a time', '5,000 per channel at a time'] },
		{
			name: 'Networks',
			cells: [
				'LinkedIn, Threads, Bluesky, X, Facebook Pages, Instagram and YouTube',
				'Those, and Pinterest, TikTok, Mastodon, Google Business Profile and Substack Notes. On YouTube only Shorts.',
				'The same as on the free plan'
			]
		},
		{ name: 'At posting time', cells: ['Your Mac has to be awake', 'Your computer can be off', 'Your computer can be off'] },
		{ name: 'X', cells: ['X charges your own developer app for each post', 'Can be one of the 3 channels', 'Costs the same as any other channel'] },
		{ name: 'AI agents', cells: ['MCP server on your Mac', 'Hosted MCP server', 'Hosted MCP server'] },
		{
			name: 'Before an agent’s post goes out',
			cells: [
				'It waits for your yes. You choose whether a yes in the chat is enough, or only one in Davandi.',
				'You ask for a draft, or give the agent a key that can’t post',
				'On Team, Buffer can hold it until a person approves'
			]
		},
		{ name: 'AI for writing', cells: ['None inside. Your own agent writes, or you do.', 'AI Assistant included', 'AI Assistant included'] },
		{
			name: 'Numbers',
			cells: ['For LinkedIn, Threads, Bluesky, X and YouTube, but not for Facebook and Instagram', '30 days of insights', 'Up to 2 years of insights']
		},
		{ name: 'Access to your accounts', cells: ['In your Mac’s Keychain', 'Kept by Buffer', 'Kept by Buffer'] },
		{ name: 'Setup', cells: ['Install with Homebrew and make a developer app for most platforms', 'Sign in to each network', 'Sign in to each network'] },
		{ name: 'Where you use it', cells: ['In the browser on your Mac', 'Web, iPhone, Android, Mac and a browser extension', 'The same as on the free plan'] },
		{ name: 'People', cells: ['One', 'One', 'One on Essentials, a whole team on Team'] },
		{ name: 'Source code', cells: ['Open, under the AGPL-3.0', 'The scheduler’s isn’t public', 'The scheduler’s isn’t public'] }
	]
};

export const WITH_POSTIZ = {
	caption: 'Davandi and Postiz side by side',
	first: 'What',
	columns: ['Davandi', 'Postiz on your server', 'Postiz Cloud'],
	rows: [
		{ name: 'Price', cells: ['Free', 'Free, and you pay for the server', 'From $29 a month, or $278 a year, for 5 channels'] },
		{ name: 'To try it', cells: ['Install with Homebrew', 'Set up the server first', '7 days free, and it asks for a card'] },
		{
			name: 'What has to run',
			cells: [
				'One program on your Mac',
				'Docker with PostgreSQL, Redis and Temporal, on at least 2 processors, 2 GB of memory and 20 GB of disk',
				'Nothing of yours'
			]
		},
		{ name: 'When a post is due', cells: ['Your Mac has to be awake', 'Your server has to be on', 'Your computer can be off'] },
		{
			name: 'Networks',
			cells: [
				'7: LinkedIn, Threads, Bluesky, X, Facebook Pages, Instagram and YouTube',
				'34 by its own count, with TikTok, Pinterest, Reddit, Mastodon, Discord, Slack and Telegram',
				'The same'
			]
		},
		{ name: 'Developer apps', cells: ['Your own, except for Bluesky', 'Your own for most networks', 'None. You only connect your accounts.'] },
		{ name: 'AI agents', cells: ['MCP server on your Mac', 'MCP server on your server', 'MCP server on every plan'] },
		{
			name: 'Before an agent’s post goes out',
			cells: [
				'It waits for your yes. You choose whether a yes in the chat is enough, or only one in Davandi.',
				'The agent can save a draft, schedule or publish. No approval step holds a post back.',
				'The same'
			]
		},
		{ name: 'People', cells: ['One', 'Roles for a team', 'Roles from the Team plan, $39 a month'] },
		{ name: 'Source code', cells: ['Open, AGPL-3.0', 'Open, AGPL-3.0', 'Open, AGPL-3.0'] }
	]
};

export const OPEN_SOURCE = {
	caption: 'Free and open source social media schedulers',
	first: 'Name',
	columns: ['Runs on', 'Networks', 'Posts by an AI agent'],
	rows: [
		{ name: 'Davandi', cells: ['Your Mac, from Terminal with Homebrew', 'LinkedIn, Threads, Bluesky, X, Facebook Pages, Instagram and YouTube', 'Need your yes, in the chat or in Davandi'] },
		{
			name: 'pendpost',
			cells: ['Your Mac, as a ready app', 'LinkedIn, X, Facebook, Instagram and YouTube, and Bluesky as a beta', 'Wait for your approval, until you change that']
		},
		{
			name: 'Dandipost',
			cells: [
				'Your Mac, as a ready app',
				'The same 7 as Davandi, and TikTok, Pinterest and Mastodon',
				'The agent can schedule them. Posting at once takes a second step.'
			]
		},
		{
			name: 'Myna',
			cells: [
				'Your Mac, as a ready app',
				'LinkedIn, Bluesky, X, Facebook Pages, Instagram, YouTube and TikTok, always with a picture or video',
				'Wait for you, until you allow them for an account'
			]
		},
		{ name: 'NEFORUM', cells: ['Your computer or phone', 'The same 7 as Davandi, and many others', 'We found no MCP server'] },
		{ name: 'Staqly', cells: ['Your Mac, from Terminal', 'The same 7 as Davandi', 'The agent can schedule and publish them'] },
		{
			name: 'Postiz',
			cells: ['Your server, with Docker', '34 by its own count', 'The agent can schedule and publish them']
		},
		{
			name: 'Mixpost Lite',
			cells: ['Your server, with PHP or Docker', 'Facebook Pages, X, Mastodon, Bluesky and Pixelfed', 'An MCP server comes only with its paid editions']
		}
	]
};
