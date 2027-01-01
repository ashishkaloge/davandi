<script lang="ts">
	import { Choice, Panel, Row, Segmented } from '@davandi/ui/primitives';
	import FontPreview from '#lib/FontPreview.svelte';
	import PlainPage from '#lib/PlainPage.svelte';
	import ThemePreview from '#lib/ThemePreview.svelte';
	import { app, COLORS, FONTS, type Theme } from '#lib/state.svelte.ts';

	const THEMES: { value: Theme; label: string }[] = [
		{ value: 'system', label: 'System' },
		{ value: 'light', label: 'Light' },
		{ value: 'dark', label: 'Dark' }
	];
</script>

<PlainPage note="Applied at once, and remembered in this browser.">
	<Panel>
		<Row title="Theme">
			<Choice label="Theme" options={[...COLORS]} value={app.color} onchange={(c) => app.setColor(c)}>
				{#snippet preview(c)}<ThemePreview color={c} />{/snippet}
			</Choice>
		</Row>
		<Row title="Light or dark">
			{#snippet control()}
				<Segmented label="Light or dark" options={THEMES} value={app.theme} onchange={(t) => app.setTheme(t)} />
			{/snippet}
		</Row>
	</Panel>
	<Panel>
		<Row title="Font">
			<Choice label="Font" options={[...FONTS]} value={app.font} onchange={(f) => app.setFont(f)}>
				{#snippet preview(f)}<FontPreview font={f} />{/snippet}
			</Choice>
		</Row>
	</Panel>
</PlainPage>
