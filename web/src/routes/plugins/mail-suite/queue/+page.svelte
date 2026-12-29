<script lang="ts">
	import Badge from '#lib/components/ui/Badge.svelte';
	import { confirmStore } from '#lib/stores/confirm.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { CheckCircle2, RefreshCw, Trash2 } from '@lucide/svelte';
</script>

<div class="space-y-4">
	<div class="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
		<div>
			<h3 class="text-sm font-semibold">Postfix Mail Queue</h3>
			<p class="mt-0.5 text-xs" style="color: var(--text-secondary);">
				Inspect deferred or held outbound emails and flush retries immediately.
			</p>
		</div>
		<button
			type="button"
			class="vp-btn vp-btn-primary self-start sm:self-auto"
			disabled={panelStore.mail.queue.length === 0}
			onclick={() => panelStore.flushMailQueue()}
		>
			<RefreshCw size={14} />
			Flush Queue ({panelStore.mail.queue.length})
		</button>
	</div>

	{#if panelStore.mail.queue.length === 0}
		<div class="vp-card flex flex-col items-center justify-center p-12 text-center">
			<CheckCircle2 size={24} style="color: var(--ok);" />
			<p class="mt-3 text-sm font-semibold">Mail queue is empty</p>
			<p class="mt-1 text-xs" style="color: var(--text-secondary);">
				All outbound messages have been delivered cleanly.
			</p>
		</div>
	{:else}
		<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
		<div tabindex="0" role="region" aria-label="Postfix mail queue" class="vp-table-wrapper">
			<table class="vp-table">
				<thead>
					<tr>
						<th>Queue ID</th>
						<th>Sender → Recipient</th>
						<th>Status</th>
						<th>Reason</th>
						<th class="text-right">Action</th>
					</tr>
				</thead>
				<tbody>
					{#each panelStore.mail.queue as item (item.id)}
						<tr>
							<th scope="row" class="font-mono text-xs">{item.id}</th>
							<td class="font-mono text-xs" style="color: var(--text-secondary);">
								<div>{item.sender}</div>
								<div style="color: var(--text-muted);">→ {item.recipient} ({item.sizeKb} KB)</div>
							</td>
							<td>
								<Badge tone={item.status === 'deferred' ? 'warn' : 'info'} dot>
									{item.status}
								</Badge>
							</td>
							<td class="max-w-xs text-xs" style="color: var(--text-secondary);">{item.reason}</td>
							<td>
								<div class="flex justify-end">
									<button
										type="button"
										class="vp-btn vp-btn-ghost p-1.5"
										style="color: var(--danger);"
										aria-label="Delete queued message {item.id}"
										onclick={async () => {
											const ok = await confirmStore.ask({
												title: 'Delete Queued Mail Message?',
												description:
													'Permanently discards this message from the Postfix queue without delivering it.',
												target: `${item.id} (${item.sender} → ${item.recipient})`,
												confirmLabel: 'Delete Message'
											});
											if (ok) panelStore.deleteMailQueueItem(item.id);
										}}
									>
										<Trash2 size={14} />
									</button>
								</div>
							</td>
						</tr>
					{/each}
				</tbody>
			</table>
		</div>
	{/if}
</div>
