<script lang="ts">
	/** The davandi, drawn large: brass, laced, with a skin at each end and one thin stick. */
	let { class: extra = '' }: { class?: string } = $props();
	const id = $props.id();
</script>

<svg class={extra} viewBox="0 0 240 212" fill="none" aria-hidden="true">
	<defs>
		<linearGradient id="{id}-brass">
			<stop stop-color="#a5660d" /><stop offset=".2" stop-color="#eeb040" /><stop offset=".36" stop-color="#ffe7a6" />
			<stop offset=".54" stop-color="#eeaa31" /><stop offset="1" stop-color="#7f4a06" />
		</linearGradient>
		<linearGradient id="{id}-hoop">
			<stop stop-color="#7b4a08" /><stop offset=".3" stop-color="#fbd47a" /><stop offset=".6" stop-color="#cf8a1d" /><stop offset="1" stop-color="#5d3504" />
		</linearGradient>
		<radialGradient id="{id}-skin" cx=".36" cy=".3" r=".85">
			<stop stop-color="#fffdf4" /><stop offset=".6" stop-color="#f3e7c8" /><stop offset="1" stop-color="#d3b98a" />
		</radialGradient>
	</defs>
	<ellipse cx="116" cy="192" rx="78" ry="13" fill="#02181a" opacity=".34" />
	<path d="M48 64C48 94 86 98 86 124C86 150 52 154 52 184A58 17 0 0 0 168 184C168 154 134 150 134 124C134 98 172 94 172 64Z" fill="url(#{id}-brass)" />
	<g stroke="#5b3706" stroke-width="3.4" opacity=".45">
		<path d="M61 84C68 104 93 106 94 124C93 144 66 150 67 190M87 91C92 106 104 110 104 124C104 142 92 154 91 196M114 92C113 108 113 112 113 124C113 144 116 160 116 198M140 89C134 106 123 110 122 124C123 142 138 154 141 194M162 80C154 102 130 106 130 124C131 144 156 150 158 187" />
	</g>
	<g stroke="#fff6df" stroke-width="1.8">
		<path d="M60 83C67 103 92 105 93 123C92 143 65 149 66 189M86 90C91 105 103 109 103 123C103 141 91 153 90 195M113 91C112 107 112 111 112 123C112 143 115 159 115 197M139 88C133 105 122 109 121 123C122 141 137 153 140 193M161 79C153 101 129 105 129 123C130 143 155 149 157 186" />
	</g>
	<path d="M85 117Q110 127 135 117L135 131Q110 141 85 131Z" fill="#a3342a" />
	<path d="M85.5 121.5Q110 131.5 134.5 121.5M85.5 126.5Q110 136.5 134.5 126.5" stroke="#d9695a" stroke-width="1.2" />
	<path d="M52 176A58 17 0 0 0 168 176V185A58 17 0 0 1 52 185Z" fill="url(#{id}-hoop)" />
	<path d="M46 60A64 20 0 0 0 174 60V71A64 20 0 0 1 46 71Z" fill="url(#{id}-hoop)" />
	<ellipse cx="110" cy="60" rx="64" ry="20" fill="#7b4a08" />
	<ellipse cx="110" cy="59" rx="60.5" ry="18" fill="url(#{id}-skin)" />
	<ellipse cx="122" cy="61" rx="20" ry="5.6" stroke="#a98a55" stroke-width=".9" opacity=".6" />
	<ellipse cx="122" cy="61" rx="33" ry="9.6" stroke="#a98a55" stroke-width=".8" opacity=".35" />
	<path d="M126 63L166 48.5" stroke="#3a2404" stroke-width="5" stroke-linecap="round" opacity=".16" />
	<path d="M122 56L214 12" stroke="#8a541c" stroke-width="6" stroke-linecap="round" />
	<path d="M122 54.5L213 11" stroke="#dca464" stroke-width="2.4" stroke-linecap="round" />
	<circle cx="122" cy="56" r="5.6" fill="#6d3d10" /><circle cx="120.5" cy="54.3" r="2" fill="#d79a58" />
</svg>
