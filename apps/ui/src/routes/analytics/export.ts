import type { PerformanceReport } from '#lib/social.ts';

function cell(value: string | number | null | undefined) {
	if (typeof value === 'number') return String(value);
	const text = value ?? '';
	// Quoting alone cannot prevent spreadsheet programs from evaluating text.
	const prefix = /^[\s\p{Cc}\p{Cf}]*[=+\-@＝＋－＠]/u.test(text) || /^[\t\r\n]/.test(text) ? "'" : '';
	return `"${prefix}${text.replaceAll('"', '""')}"`;
}

export function performanceCsv(report: PerformanceReport) {
	const rows = [
		'platform,account,version_id,published_utc,metric,latest_at,latest,day_at,day,week_at,week,change_day_to_week'
	];
	for (const group of report.accounts) {
		for (const post of [...group.top_posts, ...group.other_posts]) {
			rows.push([
				group.platform, group.account, post.version_id, post.sent_at, report.metric,
				post.latest?.at, post.latest?.value, post.day?.at, post.day?.value,
				post.week?.at, post.week?.value, post.change_day_to_week
			].map(cell).join(','));
		}
	}
	return rows.join('\r\n') + '\r\n';
}

export function download(report: PerformanceReport) {
	const file = new Blob([performanceCsv(report)], { type: 'text/csv;charset=utf-8' });
	const link = document.createElement('a');
	link.download = `davandi-${report.metric}.csv`;
	link.href = URL.createObjectURL(file);
	try {
		link.click();
	} finally {
		setTimeout(() => URL.revokeObjectURL(link.href), 1000);
	}
}
