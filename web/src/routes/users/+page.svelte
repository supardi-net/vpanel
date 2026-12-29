<script lang="ts">
	import type { PanelUser } from '#lib/api/types';
	import Badge from '#lib/components/ui/Badge.svelte';
	import Modal from '#lib/components/ui/Modal.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { toastStore } from '#lib/stores/toast.svelte';
	import { Copy, KeyRound, Lock, Plus, Trash2, Unlock, UserPlus } from '@lucide/svelte';

	let addUserOpen = $state(false);
	let addKeyOpen = $state(false);

	// User form
	let username = $state('');
	let fullName = $state('');
	let email = $state('');
	let role = $state<PanelUser['role']>('operator');
	let shell = $state('/bin/bash');
	let sudo = $state(false);

	// SSH Key form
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
			toastStore.push('Public key disalin ke clipboard', { tone: 'ok' });
		} catch {
			toastStore.push('Gagal menyalin otomatis', { tone: 'warn' });
		}
	}
</script>

<div class="space-y-8">
	<!-- Users Section -->
	<section class="space-y-4">
		<div class="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
			<div>
				<h2 class="text-lg font-semibold tracking-tight">System & Panel Users</h2>
				<p class="mt-0.5 text-xs" style="color: var(--text-secondary);">
					Kelola akun akses panel, hak <code class="font-mono">sudo</code>, dan shell login VPS.
				</p>
			</div>
			<button type="button" class="vp-btn vp-btn-primary self-start" onclick={() => (addUserOpen = true)}>
				<UserPlus size={14} />
				Tambah User
			</button>
		</div>

		<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
		<div tabindex="0" role="region" aria-label="Daftar users" class="vp-table-wrapper">
			<table class="vp-table">
				<thead>
					<tr>
						<th>User</th>
						<th>Role & Privilege</th>
						<th>Shell</th>
						<th>Login Terakhir</th>
						<th>Status</th>
						<th class="text-right">Aksi</th>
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
									<Badge tone="ok" dot>Active</Badge>
								{:else}
									<Badge tone="danger" dot>Locked</Badge>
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
											<Lock size={13} /> Lock
										{:else}
											<Unlock size={13} /> Unlock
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

	<!-- SSH Keys Section -->
	<section class="space-y-4">
		<div class="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
			<div>
				<h2 class="text-lg font-semibold tracking-tight">SSH Public Keys</h2>
				<p class="mt-0.5 text-xs" style="color: var(--text-secondary);">
					Otentikasi tanpa password via <code class="font-mono">authorized_keys</code> untuk akses SSH & CI/CD.
				</p>
			</div>
			<button type="button" class="vp-btn vp-btn-secondary self-start" onclick={() => (addKeyOpen = true)}>
				<Plus size={14} />
				Tambah SSH Key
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
								title="Salin public key"
								aria-label="Salin {key.label}"
								onclick={() => void copyKey(key.publicKey)}
							>
								<Copy size={14} />
							</button>
							<button
								type="button"
								class="vp-btn vp-btn-ghost p-1.5"
								style="color: var(--danger);"
								title="Cabut SSH key"
								aria-label="Hapus {key.label}"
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

					<div class="mt-2.5 flex items-center justify-between text-[11px]" style="color: var(--text-muted);">
						<span>Ditambahkan: {key.addedAt}</span>
						<span>Terakhir dipakai: {key.lastUsed}</span>
					</div>
				</article>
			{/each}
		</div>
	</section>
</div>

<!-- Add User Modal -->
<Modal open={addUserOpen} title="Tambah User Baru" onclose={() => (addUserOpen = false)}>
	<form id="add-user-form" onsubmit={handleCreateUser} class="space-y-3.5">
		<div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
			<label class="block space-y-1 text-xs font-medium">
				<span>Username Linux</span>
				<!-- svelte-ignore a11y_autofocus -->
				<input type="text" required autofocus bind:value={username} placeholder="devops" class="vp-input w-full font-mono" />
			</label>
			<label class="block space-y-1 text-xs font-medium">
				<span>Nama Lengkap</span>
				<input type="text" bind:value={fullName} placeholder="Tim DevOps" class="vp-input w-full" />
			</label>
		</div>

		<label class="block space-y-1 text-xs font-medium">
			<span>Email</span>
			<input type="email" bind:value={email} placeholder="devops@vpanel.dev" class="vp-input w-full" />
		</label>

		<div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
			<label class="block space-y-1 text-xs font-medium">
				<span>Role Panel</span>
				<select bind:value={role} class="vp-input w-full">
					<option value="operator">Operator</option>
					<option value="admin">Admin</option>
				</select>
			</label>
			<label class="block space-y-1 text-xs font-medium">
				<span>Login Shell</span>
				<select bind:value={shell} class="vp-input w-full font-mono">
					<option value="/bin/bash">/bin/bash</option>
					<option value="/usr/bin/zsh">/usr/bin/zsh</option>
					<option value="/usr/sbin/nologin">/usr/sbin/nologin</option>
				</select>
			</label>
		</div>

		<label class="flex items-center gap-2 pt-1 text-xs">
			<input type="checkbox" bind:checked={sudo} class="size-4 accent-indigo-500" />
			<span>Berikan akses <code class="font-mono">sudo</code> (wheel/sudo group)</span>
		</label>
	</form>

	{#snippet footer()}
		<button type="button" class="vp-btn vp-btn-secondary" onclick={() => (addUserOpen = false)}>
			Batal
		</button>
		<button type="submit" form="add-user-form" class="vp-btn vp-btn-primary">
			Buat User
		</button>
	{/snippet}
</Modal>

<!-- Add SSH Key Modal -->
<Modal open={addKeyOpen} title="Tambah SSH Public Key" onclose={() => (addKeyOpen = false)}>
	<form id="add-ssh-form" onsubmit={handleAddKey} class="space-y-3.5">
		<div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
			<label class="block space-y-1 text-xs font-medium">
				<span>Label Perangkat</span>
				<!-- svelte-ignore a11y_autofocus -->
				<input type="text" required autofocus bind:value={keyLabel} placeholder="MacBook Pro Kantor" class="vp-input w-full" />
			</label>
			<label class="block space-y-1 text-xs font-medium">
				<span>User Target</span>
				<select bind:value={keyUser} class="vp-input w-full font-mono">
					{#each panelStore.users as u (u.id)}
						<option value={u.username}>{u.username}</option>
					{/each}
				</select>
			</label>
		</div>

		<label class="block space-y-1 text-xs font-medium">
			<span>Public Key (ed25519 / rsa)</span>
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
			Batal
		</button>
		<button type="submit" form="add-ssh-form" class="vp-btn vp-btn-primary">
			Tambahkan Key
		</button>
	{/snippet}
</Modal>
