/** What each platform takes from Davandi, as its module in libs/posting has it. facts.test.ts compares the two. */
export interface Platform {
	id: string;
	name: string;
	/** Characters, and bytes on YouTube */
	text: number;
	/** Files from the computer */
	pictures: number;
	picture: string;
	video: string;
	/** What Davandi reads back from it */
	back: string;
}

export const PLATFORMS: Platform[] = [
	{ id: 'linkedin', name: 'LinkedIn', text: 3000, pictures: 4, picture: 'Up to 4', video: 'No', back: 'Comments and numbers, if LinkedIn gives your app access' },
	{ id: 'threads', name: 'Threads', text: 500, pictures: 0, picture: '1, from a public web address', video: 'No', back: 'Replies and numbers' },
	{ id: 'bluesky', name: 'Bluesky', text: 300, pictures: 4, picture: 'Up to 4', video: 'No', back: 'Replies and numbers' },
	{ id: 'x', name: 'X', text: 280, pictures: 0, picture: 'No', video: 'No', back: 'Replies and numbers, and X charges for each look' },
	{ id: 'facebook', name: 'Facebook Page', text: 63206, pictures: 4, picture: 'Up to 4', video: 'A reel of 3 to 90 seconds', back: 'Nothing yet' },
	{ id: 'instagram', name: 'Instagram', text: 2200, pictures: 0, picture: '1 JPEG, from a public web address', video: 'A reel of up to 300 MB', back: 'Nothing yet' },
	{ id: 'youtube', name: 'YouTube', text: 5000, pictures: 0, picture: 'A thumbnail for a video', video: 'A video or Short of up to 1 GB', back: 'Comments, and a report on your channel' }
];

/** The agent tools by what they are for, 24 in all. facts.test.ts compares them with mcp.rs. */
export const TOOLS = [
	{
		what: 'Write, plan and schedule',
		tools: [
			'get_posting_rules',
			'save_posts',
			'schedule_posts',
			'unschedule_posts',
			'delete_post',
			'list_posts',
			'reuse_post',
			'suggest_schedule',
			'check_duplicates',
			'save_snippet',
			'list_snippets',
			'set_up_skill'
		]
	},
	{ what: 'Comments and post numbers', tools: ['read_inbox', 'respond_to_comment', 'get_post_insights', 'get_performance_report'] },
	{ what: 'GitHub and YouTube numbers', tools: ['get_overview', 'get_repo', 'get_daily_traffic', 'get_activity', 'get_youtube'] },
	{ what: 'Setup and health', tools: ['get_setup_guide', 'check_account_health', 'change_posting_settings'] }
];
export const TOOL_COUNT = TOOLS.reduce((sum, group) => sum + group.tools.length, 0);
