<script lang="ts">
	import { panelStore } from '#lib/stores/panel.svelte';

	let serviceFilter = $state<'all' | 'postfix' | 'dovecot' | 'rspamd'>('all');

	const filteredLogs = $derived(
		serviceFilter === 'all'
			? panelStore.mail.logs
			: panelStore.mail.logs.filter((l) => l.service === serviceFilter)
	);
</script>

<div class="space-y-4">
	<div class="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
		<div>
			<h3 class="text-sm font-semibold">Mail Server Logs</h3>
			<p class="mt-0.5 text-xs" style="color: var(--text-secondary);">
				Combined delivery, IMAP auth, and Rspamd filtering stream (<code class="font-mono">/var/log/mail.log</code>).
			</p>
		</div>

		<div
			class="inline-flex rounded-lg border p-0.5 text-xs"
			style="background: var(--bg-surface-subtle); border-color: var(--border-subtle);"
		>
			{#each ['all', 'postfix', 'dovecot', 'rspamd'] as svc (svc)}
				<button
					type="button"
					onclick={() => (serviceFilter = svc as typeof serviceFilter)}
					class="rounded-md px-2.5 py-1.5 font-mono font-medium capitalize"
					style={serviceFilter === svc
						? 'background: var(--bg-surface); color: var(--text-primary); box-shadow: var(--shadow-sm);'
						: 'color: var(--text-secondary);'}
				>
					{svc}
				</button>
			{/each}
		</div>
	</div>

	<div
		class="rounded-xl border p-4 font-mono text-xs leading-relaxed"
		style="background: var(--bg-terminal); color: #e4e4e7; border-color: #27272a; color-scheme: dark;"
	>
		{#each filteredLogs as log (log.id)}
			<div class="flex gap-3 py-1">
				<span class="shrink-0 text-zinc-500">{log.timestamp}</span>
				<span
					class={[
						'w-16 shrink-0 uppercase',
						log.service === 'postfix' && 'text-sky-400',
						log.service === 'dovecot' && 'text-emerald-400',
						log.service === 'rspamd' && 'text-amber-400'
					]}
				>
					{log.service}
				</span>
				<span class={log.level === 'warn' ? 'text-amber-300' : 'text-zinc-200'}>
					{log.message}
				</span>
			</div>
		{/each}
	</div>
</div>
