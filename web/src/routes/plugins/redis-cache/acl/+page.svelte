<script lang="ts">
	import Badge from '#lib/components/ui/Badge.svelte';
	import Modal from '#lib/components/ui/Modal.svelte';
	import { confirmStore } from '#lib/stores/confirm.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { Check, Copy, KeyRound, Plus, RefreshCw, ShieldCheck, Trash2 } from '@lucide/svelte';

	const users = $derived(panelStore.redis.aclUsers);

	let modalOpen = $state(false);
	let username = $state('');
	let keyPattern = $state('~app:*');
	let permissions = $state('+@read +@write -@dangerous');
	let generatedPassword = $state('rd7_K9mP4xQ2vL8nR5wT');
	let copied = $state(false);

	const permissionPresets = [
		{
			label: 'App Cache (Safe Read/Write)',
			value: '+@read +@write -@dangerous'
		},
		{
			label: 'Read-Only Analytics / Metrics',
			value: '+@read -@write -@dangerous'
		},
		{
			label: 'Queue Worker (Lists/Streams)',
			value: '+@read +@write +@list +@stream -@dangerous -@admin'
		}
	];

	function regeneratePassword() {
		const chars = 'ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789';
		let out = 'rd7_';
		for (let i = 0; i < 18; i += 1) {
			out += chars[Math.floor(Math.random() * chars.length)];
		}
		generatedPassword = out;
		copied = false;
	}

	async function copyPassword() {
		try {
			await navigator.clipboard.writeText(generatedPassword);
			copied = true;
			setTimeout(() => (copied = false), 1800);
		} catch {
			// clipboard unavailable in insecure context
		}
	}

	function handleCreate(event: SubmitEvent) {
		event.preventDefault();
		if (!username.trim()) return;
		panelStore.addRedisAclUser({
			username,
			keyPattern,
			permissions,
			password: generatedPassword
		});
		username = '';
		keyPattern = '~app:*';
		permissions = '+@read +@write -@dangerous';
		modalOpen = false;
	}
</script>

<div class="space-y-5">
	<div class="vp-card p-5 flex flex-col justify-between gap-4 sm:flex-row sm:items-center">
		<div>
			<div class="flex items-center gap-2">
				<h3 class="text-sm font-semibold">Redis 7 ACL Users</h3>
				<Badge tone="ok" dot>Least Privilege</Badge>
			</div>
			<p class="mt-1 text-xs" style="color: var(--text-secondary);">
				Isolate every app to its own key prefix (e.g. <code class="font-mono">~shop:*</code>) and block dangerous commands like <code class="font-mono">FLUSHALL</code> or <code class="font-mono">CONFIG</code>.
			</p>
		</div>
		<button
			type="button"
			class="vp-btn vp-btn-primary shrink-0"
			onclick={() => {
				regeneratePassword();
				modalOpen = true;
			}}
		>
			<Plus size={14} />
			Add ACL User
		</button>
	</div>

	{#if users.length === 0}
		<div class="vp-card flex flex-col items-center justify-center p-12 text-center">
			<KeyRound size={28} style="color: var(--accent);" />
			<p class="mt-3 text-sm font-semibold">No Redis ACL users yet</p>
			<p class="mt-1 max-w-md text-xs" style="color: var(--text-secondary);">
				Create scoped Redis 7 ACL users restricted to specific key namespaces with dangerous commands disabled.
			</p>
			<button type="button" class="vp-btn vp-btn-primary mt-4" onclick={() => (modalOpen = true)}>
				<Plus size={14} />
				Add First ACL User
			</button>
		</div>
	{:else}
	<div class="vp-card overflow-hidden">
		<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
		<div class="vp-table-wrapper" role="region" aria-label="Redis ACL Users" tabindex="0">
			<table class="vp-table">
				<thead>
					<tr>
						<th scope="col">Username</th>
						<th scope="col">Key Namespace</th>
						<th scope="col">Command Rules</th>
						<th scope="col">Active Conns</th>
						<th scope="col">Status</th>
						<th scope="col" class="text-right">Action</th>
					</tr>
				</thead>
				<tbody>
					{#each users as user (user.id)}
						<tr>
							<th scope="row" class="font-mono text-xs font-semibold">
								<span class="inline-flex items-center gap-1.5">
									<KeyRound size={13} style="color: var(--accent);" />
									{user.username}
								</span>
							</th>
							<td class="font-mono text-xs">{user.keyPattern}</td>
							<td class="font-mono text-[11px]" style="color: var(--text-secondary);">
								{user.permissions}
							</td>
							<td class="font-mono text-xs">{user.connections}</td>
							<td>
								<Badge tone={user.enabled ? 'ok' : 'neutral'} dot>
									{user.enabled ? 'Enabled' : 'Disabled'}
								</Badge>
							</td>
							<td class="text-right">
								<button
									type="button"
									class="vp-btn vp-btn-ghost p-1.5 text-xs"
									aria-label={`Remove ACL user ${user.username}`}
									onclick={async () => {
										const ok = await confirmStore.ask({
											title: 'Remove Redis ACL User?',
											description:
												'Revokes Redis 7 ACL credentials for this user immediately.',
											target: `${user.username} (${user.keyPattern})`,
											confirmLabel: 'Remove User'
										});
										if (ok) panelStore.removeRedisAclUser(user.id);
									}}
								>
									<Trash2 size={14} style="color: var(--danger);" />
								</button>
							</td>
						</tr>
					{/each}
				</tbody>
			</table>
		</div>
	</div>
	{/if}

	<div
		class="rounded-xl border p-4 flex items-start gap-3 text-xs"
		style="border-color: var(--border-subtle); background: var(--bg-surface-subtle); color: var(--text-secondary);"
	>
		<ShieldCheck size={16} class="mt-0.5 shrink-0" style="color: var(--ok);" />
		<p>
			Connection string template:
			<code class="font-mono">redis://&lt;username&gt;:&lt;password&gt;@127.0.0.1:6379/0</code>.
			All dangerous admin commands (<code class="font-mono">-@dangerous</code>) are blocked by default.
		</p>
	</div>
</div>

<Modal
	open={modalOpen}
	title="Create Redis ACL User"
	subtitle="Grant scoped key-prefix access with an auto-generated strong password."
	onclose={() => (modalOpen = false)}
>
	<form class="space-y-4" onsubmit={handleCreate}>
		<div class="grid gap-3 sm:grid-cols-2">
			<div class="space-y-1.5">
				<label for="acl-user" class="block text-xs font-medium">Username</label>
				<!-- svelte-ignore a11y_autofocus -->
				<input
					id="acl-user"
					type="text"
					class="vp-input font-mono"
					placeholder="app_worker"
					autofocus
					required
					bind:value={username}
				/>
			</div>
			<div class="space-y-1.5">
				<label for="acl-keys" class="block text-xs font-medium">Allowed Key Pattern</label>
				<input
					id="acl-keys"
					type="text"
					class="vp-input font-mono"
					placeholder="~app:*"
					required
					bind:value={keyPattern}
				/>
			</div>
		</div>

		<div class="space-y-1.5">
			<label for="acl-perms" class="block text-xs font-medium">Permission Preset</label>
			<div class="flex flex-wrap gap-1.5 pb-1">
				{#each permissionPresets as preset (preset.value)}
					<button
						type="button"
						class="vp-btn vp-btn-secondary text-[11px]"
						onclick={() => (permissions = preset.value)}
					>
						{preset.label}
					</button>
				{/each}
			</div>
			<input
				id="acl-perms"
				type="text"
				class="vp-input font-mono text-xs"
				required
				bind:value={permissions}
			/>
		</div>

		<div class="space-y-1.5">
			<span class="block text-xs font-medium">Generated Password (shown once)</span>
			<div class="flex items-center gap-2">
				<input type="text" readonly class="vp-input font-mono text-xs" value={generatedPassword} />
				<button
					type="button"
					class="vp-btn vp-btn-secondary shrink-0"
					aria-label="Regenerate password"
					onclick={regeneratePassword}
				>
					<RefreshCw size={14} />
				</button>
				<button
					type="button"
					class="vp-btn vp-btn-secondary shrink-0"
					aria-label="Copy password"
					onclick={() => void copyPassword()}
				>
					{#if copied}
						<Check size={14} style="color: var(--ok);" />
					{:else}
						<Copy size={14} />
					{/if}
				</button>
			</div>
		</div>

		<div class="flex justify-end gap-2 pt-2">
			<button type="button" class="vp-btn vp-btn-secondary" onclick={() => (modalOpen = false)}>
				Cancel
			</button>
			<button type="submit" class="vp-btn vp-btn-primary">Create ACL User</button>
		</div>
	</form>
</Modal>
