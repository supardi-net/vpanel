<script lang="ts">
	import Badge from '#lib/components/ui/Badge.svelte';
	import Modal from '#lib/components/ui/Modal.svelte';
	import { confirmStore } from '#lib/stores/confirm.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { Plus, ShieldAlert, Unlock } from '@lucide/svelte';

	const bans = $derived(panelStore.fail2ban.bannedIps);
	const jails = $derived(panelStore.fail2ban.jails);

	let modalOpen = $state(false);
	let ip = $state('');
	let jail = $state('sshd');
	let expiresIn = $state('24h');

	function handleManualBan(event: SubmitEvent) {
		event.preventDefault();
		if (!ip.trim()) return;
		panelStore.banIpManually({ ip, jail, expiresIn });
		ip = '';
		modalOpen = false;
	}
</script>

<div class="space-y-5">
	<div class="vp-card p-5 flex flex-col justify-between gap-4 sm:flex-row sm:items-center">
		<div>
			<div class="flex items-center gap-2">
				<ShieldAlert size={16} style="color: var(--warn);" />
				<h3 class="text-sm font-semibold">Active Banned IPs</h3>
				<Badge tone={bans.length > 0 ? 'warn' : 'ok'}>{bans.length} blocked</Badge>
			</div>
			<p class="mt-1 text-xs" style="color: var(--text-secondary);">
				Packets from these addresses are dropped at the kernel firewall level. Unban immediately if a legitimate user was locked out.
			</p>
		</div>
		<button type="button" class="vp-btn vp-btn-primary shrink-0" onclick={() => (modalOpen = true)}>
			<Plus size={14} />
			Ban IP Manually
		</button>
	</div>

	<div class="vp-card overflow-hidden">
		<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
		<div class="vp-table-wrapper" role="region" aria-label="Banned IP Addresses" tabindex="0">
			<table class="vp-table">
				<thead>
					<tr>
						<th scope="col">IP Address</th>
						<th scope="col">Jail</th>
						<th scope="col">Region</th>
						<th scope="col">Attempts</th>
						<th scope="col">Banned At</th>
						<th scope="col">Expires In</th>
						<th scope="col" class="text-right">Action</th>
					</tr>
				</thead>
				<tbody>
					{#if bans.length === 0}
						<tr>
							<td colspan="7" class="py-10 text-center text-xs" style="color: var(--text-muted);">
								No active IP bans right now. Your jails are standing watch.
							</td>
						</tr>
					{:else}
						{#each bans as ban (ban.id)}
							<tr>
								<th scope="row" class="font-mono text-xs font-semibold">{ban.ip}</th>
								<td>
									<Badge tone="neutral">{ban.jail}</Badge>
								</td>
								<td class="text-xs" style="color: var(--text-secondary);">{ban.country}</td>
								<td class="font-mono text-xs">{ban.attempts}</td>
								<td class="font-mono text-xs" style="color: var(--text-secondary);">
									{ban.bannedAt}
								</td>
								<td class="font-mono text-xs">{ban.expiresIn}</td>
								<td class="text-right">
									<button
										type="button"
										class="vp-btn vp-btn-secondary text-xs"
										onclick={async () => {
											const ok = await confirmStore.ask({
												title: 'Unban IP Address?',
												description:
													'Removes the kernel firewall drop rule and allows traffic from this IP address again.',
												target: `${ban.ip} (jail: ${ban.jail})`,
												confirmLabel: 'Unban IP',
												tone: 'warn'
											});
											if (ok) panelStore.unbanIp(ban.id);
										}}
									>
										<Unlock size={13} />
										Unban
									</button>
								</td>
							</tr>
						{/each}
					{/if}
				</tbody>
			</table>
		</div>
	</div>
</div>

<Modal
	open={modalOpen}
	title="Ban IP Address Manually"
	subtitle="Immediately drop all traffic from an abusive IPv4/IPv6 address."
	onclose={() => (modalOpen = false)}
>
	<form class="space-y-4" onsubmit={handleManualBan}>
		<div class="space-y-1.5">
			<label for="ban-ip" class="block text-xs font-medium">Target IP Address</label>
			<!-- svelte-ignore a11y_autofocus -->
			<input
				id="ban-ip"
				type="text"
				class="vp-input font-mono"
				placeholder="203.0.113.77"
				autofocus
				required
				bind:value={ip}
			/>
		</div>
		<div class="grid gap-3 sm:grid-cols-2">
			<div class="space-y-1.5">
				<label for="ban-jail" class="block text-xs font-medium">Assign to Jail</label>
				<select id="ban-jail" class="vp-input font-mono" bind:value={jail}>
					{#each jails as j (j.id)}
						<option value={j.name}>{j.name}</option>
					{/each}
				</select>
			</div>
			<div class="space-y-1.5">
				<label for="ban-duration" class="block text-xs font-medium">Duration</label>
				<select id="ban-duration" class="vp-input font-mono" bind:value={expiresIn}>
					<option value="1h">1 hour</option>
					<option value="6h">6 hours</option>
					<option value="24h">24 hours</option>
					<option value="7d">7 days</option>
					<option value="Permanent">Permanent</option>
				</select>
			</div>
		</div>
		<div class="flex justify-end gap-2 pt-2">
			<button type="button" class="vp-btn vp-btn-secondary" onclick={() => (modalOpen = false)}>
				Cancel
			</button>
			<button type="submit" class="vp-btn vp-btn-danger">Ban IP Now</button>
		</div>
	</form>
</Modal>
