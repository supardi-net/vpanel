<script lang="ts">
	import {
		deleteLiveAdminPasskey,
		fetchLiveAdminPasskeys,
		finishLivePasskeyRegister,
		startLivePasskeyRegister,
		type LiveAdminPasskey
	} from '#lib/api/client';
	import { createPasskeyCredential, isWebAuthnSupported } from '#lib/api/webauthn';
	import type { PanelUser } from '#lib/api/types';
	import Badge from '#lib/components/ui/Badge.svelte';
	import Modal from '#lib/components/ui/Modal.svelte';
	import { t } from '#lib/i18n/index.svelte';
	import { confirmStore } from '#lib/stores/confirm.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { toastStore } from '#lib/stores/toast.svelte';
	import {
		CheckCircle2,
		Copy,
		Fingerprint,
		KeyRound,
		Lock,
		LogOut,
		Plus,
		QrCode,
		ShieldCheck,
		Trash2,
		Unlock,
		UserPlus
	} from '@lucide/svelte';
	import QRCode from 'qrcode';

	let activeTab = $state<'users' | 'ssh' | 'sessions'>('users');
	let addUserOpen = $state(false);
	let addKeyOpen = $state(false);
	let addTokenOpen = $state(false);

	let totpModalOpen = $state(false);
	let totpUser = $state<PanelUser | null>(null);
	let totpSecret = $state('');
	let totpQrSvg = $state('');
	let totpCode = $state('');
	let totpVerifying = $state(false);
	let totpVerified = $state(false);
	let totpVerifyMessage = $state('');
	let totpVerifyOk = $state(false);
	let totpBusyUserId = $state<string | null>(null);

	// WebAuthn Passkeys state
	let livePasskeys = $state<LiveAdminPasskey[]>([]);
	let newPasskeyName = $state('');
	let registeringPasskey = $state(false);

	async function loadLivePasskeys() {
		if (panelStore.backendMode !== 'live' || panelStore.liveApiBase === null) return;
		livePasskeys = await fetchLiveAdminPasskeys(panelStore.liveApiBase);
	}

	$effect(() => {
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			void loadLivePasskeys();
		}
	});

	async function handleRegisterPasskey(e: SubmitEvent) {
		e.preventDefault();
		const label = newPasskeyName.trim() || 'Passkey';
		if (panelStore.backendMode !== 'live' || panelStore.liveApiBase === null) {
			livePasskeys = [
				{
					id: `pk-demo-${Date.now()}`,
					username: panelStore.users[0]?.username ?? 'admin',
					name: label,
					rpId: typeof window !== 'undefined' ? window.location.hostname : 'localhost',
					createdAt: new Date().toISOString().slice(0, 19).replace('T', ' ') + ' UTC',
					lastUsedAt: null
				},
				...livePasskeys
			];
			newPasskeyName = '';
			toastStore.push(`Passkey "${label}" registered (demo)`, { tone: 'ok' });
			return;
		}
		if (!isWebAuthnSupported()) {
			toastStore.push('Passkeys require HTTPS and a modern browser', { tone: 'warn' });
			return;
		}
		registeringPasskey = true;
		try {
			const start = await startLivePasskeyRegister(panelStore.liveApiBase, label);
			if (!start.ok || !start.challengeId || !start.options) {
				toastStore.push(start.message ?? 'Could not start passkey registration', { tone: 'danger' });
				return;
			}
			const credential = await createPasskeyCredential(start.options);
			const finish = await finishLivePasskeyRegister(
				panelStore.liveApiBase,
				start.challengeId,
				credential
			);
			if (!finish.ok) {
				toastStore.push(finish.message, { tone: 'danger' });
				return;
			}
			newPasskeyName = '';
			toastStore.push(finish.message, { tone: 'ok' });
			await loadLivePasskeys();
		} catch (err) {
			toastStore.push(err instanceof Error ? err.message : 'Passkey registration cancelled', {
				tone: 'warn'
			});
		} finally {
			registeringPasskey = false;
		}
	}

	async function handleDeletePasskey(pk: LiveAdminPasskey) {
		const ok = await confirmStore.ask({
			title: `Remove passkey "${pk.name}"?`,
			description: 'This device or hardware key will no longer be able to sign in to vPanel.',
			confirmLabel: 'Remove',
			tone: 'danger'
		});
		if (!ok) return;
		if (panelStore.backendMode !== 'live' || panelStore.liveApiBase === null) {
			livePasskeys = livePasskeys.filter((item) => item.id !== pk.id);
			toastStore.push('Passkey removed', { tone: 'ok' });
			return;
		}
		const res = await deleteLiveAdminPasskey(panelStore.liveApiBase, pk.id);
		toastStore.push(res.message, { tone: res.ok ? 'ok' : 'danger' });
		if (res.ok) await loadLivePasskeys();
	}

	async function handleToggle2FA(user: PanelUser) {
		if (totpBusyUserId) return;
		if (user.twoFactorEnabled) {
			const ok = await confirmStore.ask({
				title: 'Disable 2FA TOTP?',
				description:
					'Removes the TOTP secret from this account. Password-only login will be permitted unless global 2FA enforcement is active.',
				target: `${user.username} (${user.email})`,
				confirmLabel: 'Disable 2FA'
			});
			if (!ok) return;
			totpBusyUserId = user.id;
			try {
				await panelStore.toggleUser2FA(user.id);
			} finally {
				totpBusyUserId = null;
			}
			return;
		}

		totpBusyUserId = user.id;
		try {
			const res = await panelStore.toggleUser2FA(user.id);
			if (res.ok && res.otpauthUri) {
				totpUser = user;
				totpSecret = res.totpSecret ?? '';
				totpCode = '';
				totpVerified = false;
				totpVerifyMessage = '';
				totpVerifyOk = false;
				totpQrSvg = await QRCode.toString(res.otpauthUri, {
					type: 'svg',
					margin: 2,
					width: 220,
					color: { dark: '#0f172a', light: '#ffffff' }
				});
				totpModalOpen = true;
			}
		} finally {
			totpBusyUserId = null;
		}
	}

	async function handleVerifyTotp(e: SubmitEvent) {
		e.preventDefault();
		if (!totpUser || !totpCode.trim()) return;
		totpVerifying = true;
		totpVerifyMessage = '';
		try {
			const res = await panelStore.verifyUser2FA(totpUser.id, totpCode.trim());
			totpVerifyOk = res.ok;
			totpVerifyMessage = res.message;
			if (res.ok) {
				totpVerified = true;
				toastStore.push('2FA Authenticator verified & synced', { tone: 'ok' });
			}
		} finally {
			totpVerifying = false;
		}
	}

	let tokenName = $state('');
	let tokenExpiresDays = $state(90);
	let tokenScopes = $state<string[]>(['metrics:read', 'plugins:read']);
	let newlyCreatedSecret = $state<string | null>(null);

	const availableScopes = [
		'metrics:read',
		'plugins:read',
		'docker:deploy',
		'services:reload',
		'backups:run'
	];

	function toggleScope(sc: string) {
		tokenScopes = tokenScopes.includes(sc)
			? tokenScopes.filter((s) => s !== sc)
			: [...tokenScopes, sc];
	}

	async function handleCreateToken(e: SubmitEvent) {
		e.preventDefault();
		const res = await panelStore.createApiTokenAsync({
			name: tokenName,
			scopes: tokenScopes,
			expiresDays: Number(tokenExpiresDays) || 90
		});
		if (res) {
			newlyCreatedSecret = res.secret;
			tokenName = '';
		}
	}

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

<div class="space-y-6">
	<!-- Enterprise Access Tabs -->
	<div
		class="inline-flex flex-wrap rounded-xl border p-1 text-xs"
		style="background: var(--bg-surface-subtle); border-color: var(--border-subtle);"
		role="tablist"
		aria-label="Users and access sections"
	>
		{#each [
			{ id: 'users', label: `Users & RBAC (${panelStore.users.length})` },
			{ id: 'ssh', label: `SSH Keys (${panelStore.sshKeys.length})` },
			{
				id: 'sessions',
				label: `Sessions & API Tokens (${panelStore.sessions.length + panelStore.apiTokens.length})`
			}
		] as tab (tab.id)}
			<button
				type="button"
				role="tab"
				aria-selected={activeTab === tab.id}
				class="rounded-lg px-3 py-1.5 font-medium transition-colors"
				style={activeTab === tab.id
					? 'background: var(--bg-surface); color: var(--text-primary); box-shadow: var(--shadow-sm);'
					: 'color: var(--text-secondary);'}
				onclick={() => (activeTab = tab.id as typeof activeTab)}
			>
				{tab.label}
			</button>
		{/each}
	</div>

	{#if activeTab === 'users'}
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
						<th>2FA / Passkey</th>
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
							<td>
								<div class="flex flex-wrap items-center gap-1.5">
									<button
										type="button"
										class="inline-flex items-center gap-1 rounded-full border px-2 py-0.5 text-[11px] font-medium"
										style={user.twoFactorEnabled
											? 'background: var(--ok-soft); border-color: transparent; color: var(--ok);'
											: 'background: var(--warn-soft); border-color: transparent; color: var(--warn);'}
										disabled={totpBusyUserId === user.id}
										onclick={() => void handleToggle2FA(user)}
									>
										{#if user.twoFactorEnabled}
											<ShieldCheck size={11} />
											2FA Active
										{:else}
											<QrCode size={11} />
											{totpBusyUserId === user.id ? 'Generating...' : 'Setup 2FA QR'}
										{/if}
									</button>
									{#if (user.passkeyCount ?? 0) > 0}
										<span class="inline-flex items-center gap-1 font-mono text-[10px]" style="color: var(--text-muted);">
											<Fingerprint size={11} /> {user.passkeyCount}
										</span>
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

		<!-- Passkeys / Hardware Keys (WebAuthn) -->
		<div class="vp-card p-5 space-y-4">
			<div class="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
				<div>
					<h3 class="text-sm font-semibold flex items-center gap-2">
						<Fingerprint size={15} style="color: var(--accent);" />
						Passkeys &amp; Hardware Keys (WebAuthn)
					</h3>
					<p class="mt-0.5 text-xs" style="color: var(--text-secondary);">
						Sign in passwordlessly using Touch ID, Face ID, Windows Hello, or a YubiKey.
					</p>
				</div>
				<form class="flex flex-wrap items-center gap-2" onsubmit={handleRegisterPasskey}>
					<input
						type="text"
						placeholder="Device name (e.g. MacBook Touch ID)"
						class="vp-input text-xs w-56"
						maxlength="64"
						bind:value={newPasskeyName}
					/>
					<button
						type="submit"
						class="vp-btn vp-btn-primary text-xs"
						disabled={registeringPasskey}
					>
						<Plus size={13} />
						{registeringPasskey ? 'Touch sensor…' : 'Add Passkey'}
					</button>
				</form>
			</div>

			{#if livePasskeys.length === 0}
				<p class="text-xs" style="color: var(--text-muted);">
					No passkeys registered yet. Add one above to enable Passkey sign-in on the login screen.
				</p>
			{:else}
				<div class="divide-y rounded-xl border" style="border-color: var(--border-subtle);">
					{#each livePasskeys as pk (pk.id)}
						<div class="flex items-center justify-between gap-3 px-4 py-3 text-xs">
							<div class="min-w-0">
								<p class="font-medium flex items-center gap-2">
									<Fingerprint size={13} style="color: var(--ok);" />
									{pk.name}
									<span class="font-mono text-[11px]" style="color: var(--text-muted);">({pk.rpId})</span>
								</p>
								<p class="mt-0.5 text-[11px]" style="color: var(--text-muted);">
									Added {pk.createdAt}{pk.lastUsedAt ? ` · Last used ${pk.lastUsedAt}` : ''}
								</p>
							</div>
							<button
								type="button"
								class="vp-btn vp-btn-ghost p-1.5"
								style="color: var(--danger);"
								aria-label="Remove passkey {pk.name}"
								onclick={() => void handleDeletePasskey(pk)}
							>
								<Trash2 size={14} />
							</button>
						</div>
					{/each}
				</div>
			{/if}
		</div>
	</section>
	{:else if activeTab === 'ssh'}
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
								onclick={async () => {
									const isLastKey = panelStore.sshKeys.length <= 1;
									const ok = await confirmStore.ask({
										title: 'Remove Authorized SSH Key?',
										description:
											'Revokes SSH login access for this public key from ~/.ssh/authorized_keys.',
										target: `${key.label} (${key.username})`,
										consequence: isLastKey
											? 'This is the last registered SSH key on this node. Removing it with SSH password login disabled may lock out SSH access.'
											: undefined,
										confirmLabel: isLastKey ? 'Hold to Remove Last Key' : 'Remove Key',
										mode: isLastKey ? 'hold' : 'click'
									});
									if (ok) panelStore.deleteSshKey(key.id);
								}}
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
	{:else}
	<!-- Active Sessions & Scoped API Tokens -->
	<div class="space-y-6">
		<section class="space-y-3">
			<div>
				<h2 class="text-base font-semibold tracking-tight">Active Browser Sessions</h2>
				<p class="mt-0.5 text-xs" style="color: var(--text-secondary);">
					Immediately revoke unrecognized or idle administrative sessions.
				</p>
			</div>
			<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
			<div tabindex="0" role="region" aria-label="Active browser sessions" class="vp-table-wrapper">
				<table class="vp-table">
					<thead>
						<tr>
							<th>User &amp; Device</th>
							<th>Source IP &amp; Location</th>
							<th>Last Active</th>
							<th class="text-right">Action</th>
						</tr>
					</thead>
					<tbody>
						{#each panelStore.sessions as ses (ses.id)}
							<tr>
								<th scope="row">
									<div class="flex items-center gap-2">
										<span class="font-mono text-xs font-semibold">{ses.username}</span>
										{#if ses.current}
											<Badge tone="ok" dot>Current Session</Badge>
										{/if}
									</div>
									<div class="text-xs font-normal" style="color: var(--text-secondary);">
										{ses.device}
									</div>
								</th>
								<td class="font-mono text-xs">
									<div>{ses.ip}</div>
									<div class="text-[11px]" style="color: var(--text-muted);">{ses.location}</div>
								</td>
								<td class="text-xs" style="color: var(--text-secondary);">{ses.lastActive}</td>
								<td class="text-right">
									{#if !ses.current}
										<button
											type="button"
											class="vp-btn vp-btn-danger px-2.5 py-1 text-xs"
											onclick={async () => {
												const ok = await confirmStore.ask({
													title: 'Revoke Active Session?',
													description:
														'Immediately signs out this browser session and invalidates its session cookie.',
													target: `${ses.username} · ${ses.device} (${ses.ip})`,
													confirmLabel: 'Revoke Session'
												});
												if (ok) panelStore.revokeSession(ses.id);
											}}
										>
											<LogOut size={12} />
											Revoke
										</button>
									{/if}
								</td>
							</tr>
						{/each}
					</tbody>
				</table>
			</div>
		</section>

		<section class="space-y-3">
			<div class="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
				<div>
					<h2 class="text-base font-semibold tracking-tight">Scoped API Tokens (CI/CD &amp; Automation)</h2>
					<p class="mt-0.5 text-xs" style="color: var(--text-secondary);">
						Issue least-privilege bearer tokens instead of sharing admin passwords in scripts.
					</p>
				</div>
				<button
					type="button"
					class="vp-btn vp-btn-primary self-start"
					onclick={() => {
						newlyCreatedSecret = null;
						addTokenOpen = true;
					}}
				>
					<Plus size={14} />
					Create API Token
				</button>
			</div>

			<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
			<div tabindex="0" role="region" aria-label="Scoped API tokens" class="vp-table-wrapper">
				<table class="vp-table">
					<thead>
						<tr>
							<th>Token Name &amp; Prefix</th>
							<th>Scopes</th>
							<th>Last Used / Expires</th>
							<th class="text-right">Action</th>
						</tr>
					</thead>
					<tbody>
						{#each panelStore.apiTokens as tok (tok.id)}
							<tr>
								<th scope="row">
									<div class="text-xs font-semibold">{tok.name}</div>
									<div class="font-mono text-[11px] font-normal" style="color: var(--text-muted);">
										{tok.prefix}
									</div>
								</th>
								<td>
									<div class="flex flex-wrap gap-1">
										{#each tok.scopes as sc (sc)}
											<Badge tone="neutral">{sc}</Badge>
										{/each}
									</div>
								</td>
								<td class="text-xs" style="color: var(--text-secondary);">
									<div>Used: {tok.lastUsed}</div>
									<div class="text-[11px]" style="color: var(--text-muted);">Expires: {tok.expiresAt}</div>
								</td>
								<td class="text-right">
									<button
										type="button"
										class="vp-btn vp-btn-ghost p-1.5"
										style="color: var(--danger);"
										aria-label={`Revoke ${tok.name}`}
										onclick={async () => {
											const ok = await confirmStore.ask({
												title: 'Revoke API Token?',
												description:
													'Any CI/CD pipeline or automation script using this bearer token will immediately receive HTTP 401.',
												target: `${tok.name} (${tok.prefix})`,
												confirmLabel: 'Revoke Token'
											});
											if (ok) panelStore.revokeApiToken(tok.id);
										}}
									>
										<Trash2 size={14} />
									</button>
								</td>
							</tr>
						{/each}
					</tbody>
				</table>
			</div>
		</section>
	</div>
	{/if}
</div>

<Modal
	open={addTokenOpen}
	title="Issue Scoped API Token"
	subtitle="Token secret is shown only once immediately after creation."
	onclose={() => {
		addTokenOpen = false;
		newlyCreatedSecret = null;
	}}
>
	{#if newlyCreatedSecret}
		<div class="space-y-4">
			<div
				class="rounded-xl border p-4 space-y-2"
				style="background: var(--ok-soft); border-color: transparent;"
			>
				<p class="text-xs font-semibold" style="color: var(--ok);">
					Copy your API token now — it will not be shown again!
				</p>
				<div class="flex items-center gap-2">
					<input
						type="text"
						readonly
						class="vp-input flex-1 font-mono text-xs"
						value={newlyCreatedSecret}
					/>
					<button
						type="button"
						class="vp-btn vp-btn-secondary shrink-0"
						onclick={() => void copyKey(newlyCreatedSecret ?? '')}
					>
						<Copy size={13} />
						Copy
					</button>
				</div>
			</div>
		</div>
	{:else}
		<form id="add-api-token-form" class="space-y-4" onsubmit={handleCreateToken}>
			<div class="grid gap-3 sm:grid-cols-2">
				<label class="block space-y-1 text-xs font-medium">
					<span>Token Name</span>
					<!-- svelte-ignore a11y_autofocus -->
					<input
						type="text"
						required
						autofocus
						placeholder="Terraform CI Runner"
						class="vp-input w-full"
						bind:value={tokenName}
					/>
				</label>
				<label class="block space-y-1 text-xs font-medium">
					<span>Expiration</span>
					<select class="vp-input w-full" bind:value={tokenExpiresDays}>
						<option value={30}>30 days</option>
						<option value={90}>90 days (Recommended)</option>
						<option value={180}>180 days</option>
					</select>
				</label>
			</div>

			<div class="space-y-2">
				<span class="block text-xs font-medium">Allowed Scopes</span>
				<div class="flex flex-wrap gap-2">
					{#each availableScopes as sc (sc)}
						<label
							class="inline-flex items-center gap-1.5 rounded-lg border px-2.5 py-1.5 font-mono text-xs cursor-pointer"
							style="border-color: var(--border-subtle); background: var(--bg-surface-subtle);"
						>
							<input
								type="checkbox"
								class="size-3.5 accent-indigo-500"
								checked={tokenScopes.includes(sc)}
								onchange={() => toggleScope(sc)}
							/>
							{sc}
						</label>
					{/each}
				</div>
			</div>
		</form>
	{/if}

	{#snippet footer()}
		{#if newlyCreatedSecret}
			<button
				type="button"
				class="vp-btn vp-btn-primary"
				onclick={() => {
					addTokenOpen = false;
					newlyCreatedSecret = null;
				}}
			>
				Done
			</button>
		{:else}
			<button type="button" class="vp-btn vp-btn-secondary" onclick={() => (addTokenOpen = false)}>
				Cancel
			</button>
			<button type="submit" form="add-api-token-form" class="vp-btn vp-btn-primary">
				Generate Token
			</button>
		{/if}
	{/snippet}
</Modal>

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

<Modal
	open={totpModalOpen}
	title="Pair 2FA Authenticator App"
	subtitle={totpUser ? `Scan this QR code for ${totpUser.username} with Google Authenticator, Authy, 1Password, or Bitwarden.` : ''}
	onclose={() => {
		totpModalOpen = false;
	}}
>
	<div class="space-y-4">
		<div class="flex flex-col items-center gap-3 rounded-xl border p-4" style="background: var(--bg-surface-subtle); border-color: var(--border-subtle);">
			{#if !totpVerified}
				<div
					class="w-full rounded-lg px-3 py-2 text-center text-[11px] font-medium"
					style="background: var(--warn-soft); color: var(--warn);"
				>
					2FA is NOT active yet — scan the QR code and verify your 6-digit OTP code below to activate.
				</div>
			{/if}
			{#if totpQrSvg}
				<div
					class="rounded-xl border bg-white p-3 shadow-xs [&>svg]:block [&>svg]:h-[210px] [&>svg]:w-[210px]"
					style="border-color: var(--border-subtle);"
					aria-label="2FA TOTP QR Code"
				>
					<!-- eslint-disable-next-line svelte/no-at-html-tags -->
					{@html totpQrSvg}
				</div>
			{/if}
			<p class="text-center text-[11px]" style="color: var(--text-secondary);">
				Generated 100% locally in your browser — your TOTP secret is never sent to any external QR service.
			</p>
		</div>

		{#if totpSecret}
			<div class="space-y-1.5">
				<span class="block text-xs font-medium">Manual Setup Key (Base32)</span>
				<div class="flex items-center gap-2">
					<input
						type="text"
						readonly
						class="vp-input flex-1 font-mono text-xs"
						value={totpSecret}
					/>
					<button
						type="button"
						class="vp-btn vp-btn-secondary shrink-0"
						onclick={() => void copyKey(totpSecret)}
					>
						<Copy size={13} />
						Copy
					</button>
				</div>
			</div>
		{/if}

		<form id="verify-totp-form" class="space-y-2.5" onsubmit={handleVerifyTotp}>
			<label class="block space-y-1 text-xs font-medium">
				<span>Verify 6-Digit Code from Authenticator</span>
				<div class="flex items-center gap-2">
					<input
						type="text"
						inputmode="numeric"
						autocomplete="one-time-code"
						maxlength="6"
						placeholder="123456"
						class="vp-input flex-1 font-mono text-sm tracking-[0.25em]"
						bind:value={totpCode}
					/>
					<button
						type="submit"
						class="vp-btn vp-btn-primary shrink-0"
						disabled={totpVerifying || totpCode.trim().length < 6}
					>
						<CheckCircle2 size={14} />
						{totpVerifying ? 'Checking...' : 'Verify Code'}
					</button>
				</div>
			</label>

			{#if totpVerifyMessage}
				<div
					class="rounded-lg border px-3 py-2 text-xs font-medium"
					style={totpVerifyOk
						? 'background: var(--ok-soft); border-color: transparent; color: var(--ok);'
						: 'background: var(--danger-soft); border-color: transparent; color: var(--danger);'}
				>
					{totpVerifyMessage}
				</div>
			{/if}
		</form>
	</div>

	{#snippet footer()}
		<button
			type="button"
			class="vp-btn {totpVerified ? 'vp-btn-primary' : 'vp-btn-secondary'}"
			onclick={() => {
				totpModalOpen = false;
			}}
		>
			{totpVerified ? 'Done (2FA Verified)' : 'Close'}
		</button>
	{/snippet}
</Modal>
