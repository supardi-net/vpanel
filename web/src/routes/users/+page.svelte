<script lang="ts">
	import type { PanelUser } from '#lib/api/types';
	import Badge from '#lib/components/ui/Badge.svelte';
	import Modal from '#lib/components/ui/Modal.svelte';
	import { t } from '#lib/i18n/index.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { toastStore } from '#lib/stores/toast.svelte';
	import { Copy, KeyRound, Lock, Plus, Trash2, Unlock, UserPlus } from '@lucide/svelte';

	let addUserOpen = $state(false);
	let addKeyOpen = $state(false);

	let username = $state('');
	let fullName = $state('');
	let email = $state('');
	let role = $state<PanelUser['role']>('operator');
	let shell = $state('/bin/bash');
	let sudo = $state(false);

	let keyLabel = $state('');
	let keyUser = $state('supardi');
	let publicKey = $state('');

	function handleCreateUser(e: SubmitEvent) {
		e.preventDefault();
		if (!username.trim()) return;
		panelStore.addUser({
			username: username.trim().toLowerCase(),
			fullName: fullName.trim() || username.trim(),
			email: email.trim() || `${username.trim()}@vpanel.dev`,
			role,
			shell,
			sudo
		});
		username = '';
		fullName = '';
		email = '';
		sudo = false;
		addUserOpen = false;
	}

	function handleAddKey(e: SubmitEvent) {
		e.preventDefault();
		if (!keyLabel.trim() || !publicKey.trim()) return;
		panelStore.addSshKey({
			label: keyLabel,
			username: keyUser,
			publicKey
		});
		keyLabel = '';
		publicKey = '';
		addKeyOpen = false;
	}

	async function copyKey(value: string) {
		try {
			await navigator.clipboard.writeText(value);
			toastStore.push('Public key copied to clipboard', { tone: 'ok' });
		} catch {
			toastStore.push('Could not copy automatically', { tone: 'warn' });
		}
	}
</script>

<div class="space-y-8">
	<section class="space-y-4">
		<div class="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
			<div>
				<h2 class="text-lg font-semibold tracking-tight">{t('users.title')}</h2>
				<p class="mt-0.5 text-xs" style="color: var(--text-secondary);">
					{t('users.subtitle')}
				</p>
			</div>
			<button
				type="button"
				class="vp-btn vp-btn-primary self-start"
				onclick={() => (addUserOpen = true)}
			>
				<UserPlus size={14} />
				{t('users.addUser')}
			</button>
		</div>

		<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
		<div tabindex="0" role="region" aria-label={t('users.title')} class="vp-table-wrapper">
			<table class="vp-table">
				<thead>
					<tr>
						<th>{t('users.colUser')}</th>
						<th>{t('users.colRole')}</th>
						<th>{t('users.colShell')}</th>
						<th>{t('users.colLastLogin')}</th>
						<th>{t('common.status')}</th>
						<th class="text-right">{t('common.actions')}</th>
					</tr>
				</thead>
				<tbody>
					{#each panelStore.users as user (user.id)}
						<tr>
							<th scope="row">
								<div>
									<div class="font-mono text-xs font-semibold">{user.username}</div>
									<div class="text-xs font-normal" style="color: var(--text-secondary);">
										{user.fullName} · {user.email}
									</div>
								</div>
							</th>
							<td>
								<div class="flex flex-wrap items-center gap-1.5">
									<Badge tone={user.role === 'owner' ? 'accent' : 'neutral'}>{user.role}</Badge>
									{#if user.sudo}
										<Badge tone="warn">sudo</Badge>
									{/if}
								</div>
							</td>
							<td class="font-mono text-xs" style="color: var(--text-secondary);">{user.shell}</td>
							<td class="text-xs" style="color: var(--text-secondary);">{user.lastLogin}</td>
							<td>
								{#if user.status === 'active'}
									<Badge tone="ok" dot>{t('common.active')}</Badge>
								{:else}
									<Badge tone="danger" dot>{t('users.locked')}</Badge>
								{/if}
							</td>
							<td>
								<div class="flex justify-end">
									<button
										type="button"
										class="vp-btn vp-btn-ghost px-2.5 py-1 text-xs"
										disabled={user.role === 'owner'}
										onclick={() => panelStore.toggleUserStatus(user.id)}
									>
										{#if user.status === 'active'}
											<Lock size={13} /> {t('users.lock')}
										{:else}
											<Unlock size={13} /> {t('users.unlock')}
										{/if}
									</button>
								</div>
							</td>
						</tr>
					{/each}
				</tbody>
			</table>
		</div>
	</section>

	<section class="space-y-4">
		<div class="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
			<div>
				<h2 class="text-lg font-semibold tracking-tight">{t('users.sshTitle')}</h2>
				<p class="mt-0.5 text-xs" style="color: var(--text-secondary);">
					{t('users.sshSubtitle')}
				</p>
			</div>
			<button
				type="button"
				class="vp-btn vp-btn-secondary self-start"
				onclick={() => (addKeyOpen = true)}
			>
				<Plus size={14} />
				{t('users.addSshKey')}
			</button>
		</div>

		<div class="grid grid-cols-1 gap-3 md:grid-cols-2">
			{#each panelStore.sshKeys as key (key.id)}
				<article class="vp-card flex flex-col justify-between p-4">
					<div class="flex items-start justify-between gap-3">
						<div class="flex items-start gap-3">
							<div
								class="flex size-9 shrink-0 items-center justify-center rounded-lg"
								style="background: var(--bg-surface-subtle); color: var(--accent);"
							>
								<KeyRound size={16} />
							</div>
							<div class="min-w-0">
								<h3 class="text-sm font-semibold">{key.label}</h3>
								<p class="mt-0.5 font-mono text-[11px]" style="color: var(--text-secondary);">
									user: {key.username} · {key.algorithm}
								</p>
							</div>
						</div>
						<div class="flex items-center gap-1">
							<button
								type="button"
								class="vp-btn vp-btn-ghost p-1.5"
								aria-label="Copy {key.label}"
								onclick={() => void copyKey(key.publicKey)}
							>
								<Copy size={14} />
							</button>
							<button
								type="button"
								class="vp-btn vp-btn-ghost p-1.5"
								style="color: var(--danger);"
								aria-label="{t('common.delete')} {key.label}"
								onclick={() => panelStore.deleteSshKey(key.id)}
							>
								<Trash2 size={14} />
							</button>
						</div>
					</div>

					<div
						class="mt-3 truncate rounded-md px-2.5 py-1.5 font-mono text-[11px]"
						style="background: var(--bg-surface-subtle); color: var(--text-secondary);"
					>
						{key.fingerprint}
					</div>

					<div
						class="mt-2.5 flex items-center justify-between text-[11px]"
						style="color: var(--text-muted);"
					>
						<span>{t('users.addedAt', { date: key.addedAt })}</span>
						<span>{t('users.lastUsed', { time: key.lastUsed })}</span>
					</div>
				</article>
			{/each}
		</div>
	</section>
</div>

<Modal open={addUserOpen} title={t('users.modalAddUser')} onclose={() => (addUserOpen = false)}>
	<form id="add-user-form" onsubmit={handleCreateUser} class="space-y-3.5">
		<div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
			<label class="block space-y-1 text-xs font-medium">
				<span>{t('users.linuxUsername')}</span>
				<!-- svelte-ignore a11y_autofocus -->
				<input
					type="text"
					required
					autofocus
					bind:value={username}
					placeholder="devops"
					class="vp-input w-full font-mono"
				/>
			</label>
			<label class="block space-y-1 text-xs font-medium">
				<span>{t('users.fullName')}</span>
				<input type="text" bind:value={fullName} placeholder="DevOps Team" class="vp-input w-full" />
			</label>
		</div>

		<label class="block space-y-1 text-xs font-medium">
			<span>{t('users.email')}</span>
			<input type="email" bind:value={email} placeholder="devops@vpanel.dev" class="vp-input w-full" />
		</label>

		<div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
			<label class="block space-y-1 text-xs font-medium">
				<span>{t('users.panelRole')}</span>
				<select bind:value={role} class="vp-input w-full">
					<option value="operator">Operator</option>
					<option value="admin">Admin</option>
				</select>
			</label>
			<label class="block space-y-1 text-xs font-medium">
				<span>{t('users.loginShell')}</span>
				<select bind:value={shell} class="vp-input w-full font-mono">
					<option value="/bin/bash">/bin/bash</option>
					<option value="/usr/bin/zsh">/usr/bin/zsh</option>
					<option value="/usr/sbin/nologin">/usr/sbin/nologin</option>
				</select>
			</label>
		</div>

		<label class="flex items-center gap-2 pt-1 text-xs">
			<input type="checkbox" bind:checked={sudo} class="size-4 accent-indigo-500" />
			<span>{t('users.grantSudo')}</span>
		</label>
	</form>

	{#snippet footer()}
		<button type="button" class="vp-btn vp-btn-secondary" onclick={() => (addUserOpen = false)}>
			{t('common.cancel')}
		</button>
		<button type="submit" form="add-user-form" class="vp-btn vp-btn-primary">
			{t('users.createUser')}
		</button>
	{/snippet}
</Modal>

<Modal open={addKeyOpen} title={t('users.modalAddKey')} onclose={() => (addKeyOpen = false)}>
	<form id="add-ssh-form" onsubmit={handleAddKey} class="space-y-3.5">
		<div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
			<label class="block space-y-1 text-xs font-medium">
				<span>{t('users.deviceLabel')}</span>
				<!-- svelte-ignore a11y_autofocus -->
				<input
					type="text"
					required
					autofocus
					bind:value={keyLabel}
					placeholder="Workstation Laptop"
					class="vp-input w-full"
				/>
			</label>
			<label class="block space-y-1 text-xs font-medium">
				<span>{t('users.targetUser')}</span>
				<select bind:value={keyUser} class="vp-input w-full font-mono">
					{#each panelStore.users as u (u.id)}
						<option value={u.username}>{u.username}</option>
					{/each}
				</select>
			</label>
		</div>

		<label class="block space-y-1 text-xs font-medium">
			<span>{t('users.publicKey')}</span>
			<textarea
				rows="4"
				required
				bind:value={publicKey}
				placeholder="ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAI... user@host"
				class="vp-input w-full font-mono text-xs"
			></textarea>
		</label>
	</form>

	{#snippet footer()}
		<button type="button" class="vp-btn vp-btn-secondary" onclick={() => (addKeyOpen = false)}>
			{t('common.cancel')}
		</button>
		<button type="submit" form="add-ssh-form" class="vp-btn vp-btn-primary">
			{t('users.addKeyBtn')}
		</button>
	{/snippet}
</Modal>
