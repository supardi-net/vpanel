<script lang="ts">
	import type { CronJob } from '#lib/api/types';
	import Badge from '#lib/components/ui/Badge.svelte';
	import Modal from '#lib/components/ui/Modal.svelte';
	import Skeleton from '#lib/components/ui/Skeleton.svelte';
	import { t } from '#lib/i18n/index.svelte';
	import { confirmStore } from '#lib/stores/confirm.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { FileText, Play, Plus, Power, Trash2 } from '@lucide/svelte';

	let addOpen = $state(false);
	let viewingLogJobId = $state<string | null>(null);
	const viewingLogJob = $derived<CronJob | null>(
		viewingLogJobId ? panelStore.cronJobs.find((j) => j.id === viewingLogJobId) ?? null : null
	);
	let name = $state('');
	let schedule = $state('0 2 * * *');
	let humanSchedule = $state('Daily at 02:00');
	let command = $state('');
	let user = $state('root');

	const presets = [
		{ expr: '*/5 * * * *', label: 'Every 5 mins' },
		{ expr: '0 * * * *', label: 'Hourly' },
		{ expr: '0 2 * * *', label: 'Daily 02:00' },
		{ expr: '0 6 * * 1', label: 'Monday 06:00' }
	];

	function handleAdd(e: SubmitEvent) {
		e.preventDefault();
		if (!name.trim() || !schedule.trim() || !command.trim()) return;
		panelStore.addCronJob({
			name: name.trim(),
			schedule: schedule.trim(),
			humanSchedule: humanSchedule.trim() || schedule.trim(),
			command: command.trim(),
			user,
			enabled: true
		});
		name = '';
		command = '';
		addOpen = false;
	}
</script>

<div class="space-y-5">
	<div class="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
		<div>
			<h2 class="text-lg font-semibold tracking-tight">{t('cron.title')}</h2>
			<p class="mt-0.5 text-xs" style="color: var(--text-secondary);">
				{t('cron.subtitle')}
			</p>
		</div>

		<button type="button" class="vp-btn vp-btn-primary self-start" onclick={() => (addOpen = true)}>
			<Plus size={15} />
			{t('cron.addJob')}
		</button>
	</div>

	{#if !panelStore.isSectionLoading('cron') && panelStore.cronJobs.length === 0}
		<div class="vp-card flex flex-col items-center justify-center p-12 text-center">
			<FileText size={28} style="color: var(--accent);" />
			<p class="mt-3 text-sm font-semibold">No scheduled cron jobs yet</p>
			<p class="mt-1 max-w-md text-xs" style="color: var(--text-secondary);">
				Automate backups, log rotation, or maintenance scripts on a reliable schedule.
			</p>
			<button type="button" class="vp-btn vp-btn-primary mt-4" onclick={() => (addOpen = true)}>
				<Plus size={14} />
				{t('cron.addJob')}
			</button>
		</div>
	{:else}
	<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
	<div tabindex="0" role="region" aria-label={t('cron.title')} class="vp-table-wrapper">
		<table class="vp-table">
			<thead>
				<tr>
					<th>{t('cron.colTask')}</th>
					<th>{t('cron.colSchedule')}</th>
					<th>{t('cron.colUser')}</th>
					<th>{t('cron.colLastRun')}</th>
					<th class="text-right">{t('common.actions')}</th>
				</tr>
			</thead>
			<tbody>
				{#if panelStore.isSectionLoading('cron')}
					{#each [1, 2, 3, 4] as row (row)}
						<tr aria-busy="true">
							<td colspan="5" class="py-3">
								<div class="flex items-center justify-between gap-4">
									<div class="space-y-1.5 flex-1">
										<Skeleton class="h-4 w-44" />
										<Skeleton class="h-3 w-64" />
									</div>
									<Skeleton class="h-5 w-20 rounded-full" />
									<Skeleton class="h-7 w-24 rounded-lg" />
								</div>
							</td>
						</tr>
					{/each}
				{:else}
				{#each panelStore.cronJobs as job (job.id)}
					<tr>
						<th scope="row">
							<div class="space-y-1">
								<div class="flex items-center gap-2">
									<span class="text-sm font-medium">{job.name}</span>
									{#if !job.enabled}
										<Badge tone="neutral">{t('common.disabled')}</Badge>
									{/if}
								</div>
								<code
									class="block max-w-md truncate rounded px-2 py-0.5 font-mono text-[11px]"
									style="background: var(--bg-surface-subtle); color: var(--text-secondary);"
								>
									{job.command}
								</code>
							</div>
						</th>
						<td>
							<div class="font-mono text-xs font-semibold">{job.schedule}</div>
							<div class="text-xs" style="color: var(--text-muted);">{job.humanSchedule}</div>
						</td>
						<td class="font-mono text-xs" style="color: var(--text-secondary);">{job.user}</td>
						<td>
							<div class="space-y-1">
								{#if job.lastStatus === 'success'}
									<Badge tone="ok" dot>{t('cron.statusSuccess')}</Badge>
								{:else if job.lastStatus === 'failed'}
									<Badge tone="danger" dot>{t('cron.statusFailed')}</Badge>
								{:else}
									<Badge tone="neutral">{t('cron.statusNever')}</Badge>
								{/if}
								<div class="text-[11px]" style="color: var(--text-muted);">
									{job.lastRun}
									{#if job.lastExitCode !== undefined}
										· exit {job.lastExitCode}
									{/if}
								</div>
							</div>
						</td>
						<td>
							<div class="flex items-center justify-end gap-1">
								<button
									type="button"
									class="vp-btn vp-btn-secondary px-2.5 py-1 text-xs"
									onclick={() => panelStore.runCronJobNow(job.id)}
								>
									<Play size={12} />
									{t('common.run')}
								</button>
								<button
									type="button"
									class="vp-btn vp-btn-ghost p-1.5"
									title="View last execution output"
									aria-label="Output {job.name}"
									onclick={() => (viewingLogJobId = job.id)}
								>
									<FileText size={14} />
								</button>
								<button
									type="button"
									class="vp-btn vp-btn-ghost p-1.5"
									aria-label="Toggle {job.name}"
									onclick={() => panelStore.toggleCronJob(job.id)}
								>
									<Power size={14} />
								</button>
								<button
									type="button"
									class="vp-btn vp-btn-ghost p-1.5"
									style="color: var(--danger);"
									aria-label="{t('common.delete')} {job.name}"
									onclick={async () => {
										const ok = await confirmStore.ask({
											title: 'Delete Cron Job?',
											description:
												'Removes this scheduled task from crontab. Automated executions will stop immediately.',
											target: `${job.name} (${job.schedule})`,
											confirmLabel: 'Delete Job'
										});
										if (ok) panelStore.deleteCronJob(job.id);
									}}
								>
									<Trash2 size={14} />
								</button>
							</div>
						</td>
					</tr>
				{/each}
				{/if}
			</tbody>
		</table>
	</div>
	{/if}
</div>

<Modal
	open={addOpen}
	title={t('cron.modalTitle')}
	subtitle={t('cron.modalSubtitle')}
	onclose={() => (addOpen = false)}
>
	<form id="add-cron-form" onsubmit={handleAdd} class="space-y-4">
		<label class="block space-y-1.5 text-xs font-medium">
			<span>{t('cron.taskName')}</span>
			<!-- svelte-ignore a11y_autofocus -->
			<input
				type="text"
				required
				autofocus
				bind:value={name}
				placeholder="Database Nightly Cleanup"
				class="vp-input w-full"
			/>
		</label>

		<div class="space-y-1.5">
			<span class="block text-xs font-medium">{t('cron.quickPresets')}</span>
			<div class="flex flex-wrap gap-1.5">
				{#each presets as preset (preset.expr)}
					<button
						type="button"
						class="rounded-md border px-2.5 py-1 text-xs"
						style={schedule === preset.expr
							? 'background: var(--accent-soft); color: var(--accent); border-color: var(--accent-border);'
							: 'background: var(--bg-surface-subtle); color: var(--text-secondary); border-color: var(--border-subtle);'}
						onclick={() => {
							schedule = preset.expr;
							humanSchedule = preset.label;
						}}
					>
						{preset.label}
					</button>
				{/each}
			</div>
		</div>

		<div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
			<label class="block space-y-1.5 text-xs font-medium">
				<span>{t('cron.expression')}</span>
				<input type="text" required bind:value={schedule} class="vp-input w-full font-mono" />
			</label>
			<label class="block space-y-1.5 text-xs font-medium">
				<span>{t('cron.runAsUser')}</span>
				<select bind:value={user} class="vp-input w-full font-mono">
					<option value="root">root</option>
					<option value="deploy">deploy</option>
					<option value="www-data">www-data</option>
				</select>
			</label>
		</div>

		<label class="block space-y-1.5 text-xs font-medium">
			<span>{t('cron.command')}</span>
			<input
				type="text"
				required
				bind:value={command}
				placeholder="/usr/local/bin/backup.sh --quiet"
				class="vp-input w-full font-mono"
			/>
		</label>
	</form>

	{#snippet footer()}
		<button type="button" class="vp-btn vp-btn-secondary" onclick={() => (addOpen = false)}>
			{t('common.cancel')}
		</button>
		<button type="submit" form="add-cron-form" class="vp-btn vp-btn-primary">
			{t('cron.saveJob')}
		</button>
	{/snippet}
</Modal>

<!-- Last Execution Output Modal -->
<Modal
	open={viewingLogJob !== null}
	title={viewingLogJob ? `Execution Output — ${viewingLogJob.name}` : 'Execution Output'}
	subtitle={viewingLogJob
		? `Last run: ${viewingLogJob.lastRun} · Exit code: ${viewingLogJob.lastExitCode ?? 'N/A'}${viewingLogJob.lastDurationMs ? ` · ${viewingLogJob.lastDurationMs}ms` : ''}`
		: undefined}
	size="lg"
	onclose={() => (viewingLogJobId = null)}
>
	{#if viewingLogJob}
		<pre
			class="overflow-x-auto rounded-lg border p-4 font-mono text-xs leading-relaxed whitespace-pre-wrap"
			style="background: var(--bg-terminal); color: #e4e4e7; border-color: #27272a; color-scheme: dark;"
		>{viewingLogJob.lastOutput ?? 'No execution output captured yet. Click Run to execute this job now.'}</pre>
	{/if}
	{#snippet footer()}
		{#if viewingLogJob}
			<button
				type="button"
				class="vp-btn vp-btn-secondary"
				onclick={() => panelStore.runCronJobNow(viewingLogJob.id)}
			>
				<Play size={13} />
				Run Again
			</button>
		{/if}
		<button type="button" class="vp-btn vp-btn-primary" onclick={() => (viewingLogJobId = null)}>
			{t('common.close')}
		</button>
	{/snippet}
</Modal>
