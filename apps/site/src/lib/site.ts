/** Every page of the site. The header, footer, sitemap, llms.txt and search data all come from this list. */
export interface Page {
	path: string;
	/** Short, for links and the breadcrumb */
	name: string;
	/** The one h1 */
	heading: string;
	/** For the browser tab and search results, where about 60 characters fit */
	title: string;
	/** For search results, where about 155 characters fit */
	description: string;
	/** The day its facts were last read at their source. Change it only together with the text. */
	updated: string;
	/** A text with an author, and not the home page or the policy */
	article?: boolean;
}

export const HOME: Page = {
	path: '/',
	name: 'Davandi',
	heading: 'A free, open source social media scheduler for your Mac',
	title: 'Davandi: free, open source social media scheduler for Mac',
	description: 'Claude, Codex or you write the posts. You approve each one, and it goes from your own Mac to LinkedIn, Threads, Bluesky, X, Facebook, Instagram or YouTube.',
	updated: '2027-01-01'
};

export const BUFFER: Page = {
	path: '/buffer-alternative/',
	name: 'Buffer alternative',
	heading: 'A free, open source alternative to Buffer, for your Mac',
	title: 'Free, open source Buffer alternative for Mac | Davandi',
	description: 'Davandi and Buffer, the social media scheduler, side by side: price, limits, platforms, AI agents and approval, and when Buffer is the better choice.',
	updated: '2027-01-01',
	article: true
};

export const POSTIZ: Page = {
	path: '/postiz-alternative/',
	name: 'Postiz alternative',
	heading: 'A Postiz alternative without a server or Docker',
	title: 'Postiz alternative without a server or Docker | Davandi',
	description: 'Both are free, open source schedulers that AI agents can use. Postiz runs on a server, Davandi is one program on your Mac. How to choose between them.',
	updated: '2027-01-01',
	article: true
};

export const MCP: Page = {
	path: '/mcp-server/',
	name: 'MCP server',
	heading: 'An MCP server that lets Claude or Codex post for you, after your yes',
	title: 'MCP server to post on social media from your Mac | Davandi',
	description: 'Connect Claude Code, Codex or another AI agent to LinkedIn, Threads, Bluesky, X and more. 24 tools on your own Mac, with your keys and your yes for each post.',
	updated: '2027-01-02',
	article: true
};

export const TRAFFIC: Page = {
	path: '/github-traffic/',
	name: 'GitHub traffic',
	heading: 'How to keep GitHub traffic for longer than 14 days',
	title: 'How to keep GitHub traffic longer than 14 days',
	description: 'GitHub shows a repo’s views and clones for 14 days only. Three free ways to keep them: one small script, a scheduled GitHub Action, or a dashboard on your Mac.',
	updated: '2027-01-01',
	article: true
};

export const SCHEDULE: Page = {
	path: '/schedule-threads-bluesky-linkedin/',
	name: 'Threads, Bluesky and LinkedIn',
	heading: 'How to schedule posts to Threads, Bluesky and LinkedIn for free',
	title: 'Schedule posts to Threads, Bluesky and LinkedIn for free',
	description: 'The free ways to schedule one post for Threads, Bluesky and LinkedIn, and how to connect your own accounts step by step without paying for a scheduler.',
	updated: '2027-01-01',
	article: true
};

export const PRIVACY: Page = {
	path: '/privacy/',
	name: 'Privacy',
	heading: 'Privacy policy',
	title: 'Privacy policy | Davandi',
	description: 'What Davandi keeps on your Mac, what it sends and to whom, what this website records, and how to delete everything.',
	updated: '2027-01-01'
};

export const PAGES = [HOME, BUFFER, POSTIZ, MCP, TRAFFIC, SCHEDULE, PRIVACY];
