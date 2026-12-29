<script lang="ts">
	import type { PgHbaRule } from '#lib/api/types';
	import Badge from '#lib/components/ui/Badge.svelte';
	import Modal from '#lib/components/ui/Modal.svelte';
	import { t } from '#lib/i18n/index.svelte';
	import { confirmStore } from '#lib/stores/confirm.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { Plus, ShieldCheck, Trash2 } from '@lucide/svelte';

	let addOpen = $state(false);
	let ruleType = $state<PgHbaRule['type']>('hostssl');
	let database = $state('all');
	let user = $state('all');
	let address = $state('10.10.0.0/16');
	let method = $state<PgHbaRule['method']>('scram-sha-256');
	let comment = $state('');

	function handleAdd(e: SubmitEvent) {
		e.preventDefault();
		if (!address.trim()) return;
		panelStore.addPgHbaRule({
			type: ruleType,
			database: database.trim() || 'all',
			user: user.trim() || 'all',
			address: address.trim(),
			method,
			comment: comment.trim() || 'Custom access rule'
		});
		comment = '';
		addOpen = false;
	}
</script>

<div class="space-y-5">
	<section class="vp-card space-y-4 p-5">
		<div class="flex items-center gap-2">
			<ShieldCheck size={16} style="color: var(--ok);" />
			<div>
				<h3 class="text-sm font-semibold">Network Exposure & TLS Enforcement</h3>
				<p class="text-xs" style="color: var(--text-secondary);">
					Keep PostgreSQL bound to <code class="font-mono">127.0.0.1</code> unless remote VPC nodes
					connect over TLS.
				</p>
			</div>
		</div>

		<div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
			<button
				type="button"
				onclick={() => panelStore.updatePgTuning({ listenAddress: '127.0.0.1', sslRequired: true })}
				class="rounded-xl border p-3.5 text-left"
				style={panelStore.postgres.tuning.listenAddress === '127.0.0.1'
					? 'background: var(--accent-soft); border-color: var(--accent);'
					: 'background: var(--bg-surface-subtle); border-color: var(--border-subtle);'}
			>
				<div class="flex items-center justify-between">
					<span class="font-mono text-xs font-semibold">127.0.0.1 (Localhost Only)</span>
					<Badge tone="ok">Recommended</Badge>
				</div>
				<p class="mt-1 text-[11px]" style="color: var(--text-secondary);">
					Zero public attack surface. Apps on this server connect locally with TLS.
				</p>
			</button>

			<button
				type="button"
				onclick={() => panelStore.updatePgTuning({ listenAddress: '0.0.0.0', sslRequired: true })}
				class="rounded-xl border p-3.5 text-left"
				style={panelStore.postgres.tuning.listenAddress === '0.0.0.0'
					? 'background: var(--warn-soft); border-color: var(--warn);'
					: 'background: var(--bg-surface-subtle); border-color: var(--border-subtle);'}
			>
				<div class="flex items-center justify-between">
					<span class="font-mono text-xs font-semibold">0.0.0.0 (Allow Remote via pg_hba)</span>
					<Badge tone="warn">VPC / TLS Required</Badge>
				</div>
				<p class="mt-1 text-[11px]" style="color: var(--text-secondary);">
					Requires explicit CIDR allowlist below + hostssl encryption.
				</p>
			</button>
		</div>
	</section>

	<div class="space-y-3">
		<div class="flex items-center justify-between">
			<h4 class="text-sm font-semibold">Host-Based Authentication (`pg_hba.conf`)</h4>
			<button type="button" class="vp-btn vp-btn-primary" onclick={() => (addOpen = true)}>
				<Plus size={14} />
				Add pg_hba Rule
			</button>
		</div>

		<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
		<div tabindex="0" role="region" aria-label="pg_hba rules" class="vp-table-wrapper">
			<table class="vp-table">
				<thead>
					<tr>
						<th>Type</th>
						<th>Database / User</th>
						<th>Source CIDR</th>
						<th>Method</th>
						<th>Comment</th>
						<th class="text-right">Action</th>
					</tr>
				</thead>
				<tbody>
					{#each panelStore.postgres.hbaRules as rule (rule.id)}
						<tr>
							<th scope="row">
								<Badge tone={rule.type === 'hostssl' ? 'ok' : rule.type === 'local' ? 'info' : 'warn'}>
									{rule.type}
								</Badge>
							</th>
							<td class="font-mono text-xs" style="color: var(--text-secondary);">
								{rule.database} / {rule.user}
							</td>
							<td class="font-mono text-xs">{rule.address}</td>
							<td class="font-mono text-xs" style="color: var(--text-secondary);">{rule.method}</td>
							<td class="text-xs" style="color: var(--text-secondary);">{rule.comment}</td>
							<td>
								<div class="flex justify-end">
									<button
										type="button"
										class="vp-btn vp-btn-ghost p-1.5"
										style="color: var(--danger);"
										disabled={rule.type === 'local'}
										aria-label="Remove rule {rule.address}"
										onclick={async () => {
											const ok = await confirmStore.ask({
												title: 'Delete pg_hba.conf Rule?',
												description:
													'Removes this client authentication rule and reloads PostgreSQL access control.',
												target: `${rule.type} ${rule.database}/${rule.user} ${rule.address} (${rule.method})`,
												confirmLabel: 'Delete Rule'
											});
											if (ok) panelStore.removePgHbaRule(rule.id);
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
	</div>
</div>

<Modal open={addOpen} title="Add pg_hba.conf Rule" onclose={() => (addOpen = false)}>
	<form id="add-hba-form" onsubmit={handleAdd} class="space-y-3.5">
		<div class="grid grid-cols-2 gap-3">
			<label class="block space-y-1 text-xs font-medium">
				<span>Connection Type</span>
				<select bind:value={ruleType} class="vp-input w-full font-mono">
					<option value="hostssl">hostssl (TLS Required)</option>
					<option value="host">host (Plain / TLS)</option>
				</select>
			</label>
			<label class="block space-y-1 text-xs font-medium">
				<span>Auth Method</span>
				<select bind:value={method} class="vp-input w-full font-mono">
					<option value="scram-sha-256">scram-sha-256</option>
					<option value="reject">reject (Block)</option>
				</select>
			</label>
		</div>
		<label class="block space-y-1 text-xs font-medium">
			<span>Source IP / CIDR</span>
			<!-- svelte-ignore a11y_autofocus -->
			<input type="text" required autofocus bind:value={address} class="vp-input w-full font-mono" />
		</label>
		<div class="grid grid-cols-2 gap-3">
			<label class="block space-y-1 text-xs font-medium">
				<span>Database</span>
				<input type="text" bind:value={database} class="vp-input w-full font-mono" />
			</label>
			<label class="block space-y-1 text-xs font-medium">
				<span>Role / User</span>
				<input type="text" bind:value={user} class="vp-input w-full font-mono" />
			</label>
		</div>
		<label class="block space-y-1 text-xs font-medium">
			<span>Comment</span>
			<input type="text" bind:value={comment} placeholder="App server private IP" class="vp-input w-full" />
		</label>
	</form>

	{#snippet footer()}
		<button type="button" class="vp-btn vp-btn-secondary" onclick={() => (addOpen = false)}>
			{t('common.cancel')}
		</button>
		<button type="submit" form="add-hba-form" class="vp-btn vp-btn-primary">
			Apply Rule
		</button>
	{/snippet}
</Modal>
