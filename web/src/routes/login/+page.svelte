<script lang="ts">
	import { goto } from '$app/navigation';
	import {
		fetchLivePasskeyStatus,
		finishLivePasskeyLogin,
		loginLive,
		startLivePasskeyLogin
	} from '#lib/api/client';
	import { getPasskeyAssertion, isWebAuthnSupported } from '#lib/api/webauthn';
	import BrandLogo from '#lib/components/ui/BrandLogo.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { themeStore } from '#lib/stores/theme.svelte';
	import { Eye, EyeOff, Fingerprint, KeyRound, Moon, Sun } from '@lucide/svelte';

	let username = $state('');
	let password = $state('');
	let showPassword = $state(false);
	let totpCode = $state('');
	let step = $state<'credentials' | 'totp'>('credentials');
	let errorMsg = $state('');
	let submitting = $state(false);
	let passkeySubmitting = $state(false);
	let livePasskeyCount = $state(0);

	$effect(() => {
		if (panelStore.backendMode === 'live' && panelStore.authenticated) {
			void goto('/');
		}
	});

	$effect(() => {
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			const base = panelStore.liveApiBase;
			void fetchLivePasskeyStatus(base).then((st) => {
				livePasskeyCount = st.registeredCount;
			});
		}
	});

	const showPasskeyOption = $derived(
		panelStore.backendMode !== 'live' || (livePasskeyCount > 0 && isWebAuthnSupported())
	);

	async function handlePasskeyLogin() {
		errorMsg = '';
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			passkeySubmitting = true;
			try {
				const start = await startLivePasskeyLogin(panelStore.liveApiBase);
				if (!start.ok || !start.challengeId || !start.options) {
					errorMsg = start.message ?? 'Passkey sign-in unavailable.';
					return;
				}
				const assertion = await getPasskeyAssertion(start.options);
				const finish = await finishLivePasskeyLogin(
					panelStore.liveApiBase,
					start.challengeId,
					assertion
				);
				if (!finish.ok || !finish.session) {
					errorMsg = finish.message;
					return;
				}
				await panelStore.refreshLiveDataAfterLogin(finish.session.username);
				panelStore.recordLoginEvent('passkey', finish.session.username);
				await goto('/');
			} catch (err) {
				errorMsg = err instanceof Error ? err.message : 'Passkey sign-in failed.';
			} finally {
				passkeySubmitting = false;
			}
			return;
		}
		panelStore.recordLoginEvent('passkey', username.trim() || 'supardi');
		await goto('/');
	}

	async function handleCredentials(e: SubmitEvent) {
		e.preventDefault();
		errorMsg = '';
		if (!username.trim() || !password.trim()) {
			errorMsg = 'Username and password are required.';
			return;
		}
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null && !panelStore.liveTotpEnabled) {
			submitting = true;
			const res = await loginLive(panelStore.liveApiBase, username.trim(), password);
			submitting = false;
			if (!res.ok) {
				errorMsg = res.message;
				return;
			}
			await panelStore.refreshLiveDataAfterLogin(res.session.username);
			panelStore.recordLoginEvent('password-totp', res.session.username);
			await goto('/');
			return;
		}
		step = 'totp';
	}

	async function handleTotpVerify(e: SubmitEvent) {
		e.preventDefault();
		errorMsg = '';
		const clean = totpCode.replace(/\s+/g, '');
		if (!/^\d{6}$/.test(clean)) {
			errorMsg = 'Enter a valid 6-digit verification code.';
			return;
		}
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null) {
			submitting = true;
			const res = await loginLive(panelStore.liveApiBase, username.trim(), password, clean);
			submitting = false;
			if (!res.ok) {
				errorMsg = res.message;
				return;
			}
			await panelStore.refreshLiveDataAfterLogin(res.session.username);
			panelStore.recordLoginEvent('password-totp', res.session.username);
			await goto('/');
			return;
		}
		panelStore.recordLoginEvent('password-totp', username.trim() || 'supardi');
		await goto('/');
	}
</script>

<div class="relative flex min-h-dvh items-center justify-center px-4 py-10">
	<button
		type="button"
		class="vp-btn vp-btn-secondary fixed top-4 right-4 p-2"
		onclick={() => themeStore.toggleQuick()}
		aria-label={themeStore.resolved === 'dark' ? 'Switch to light mode' : 'Switch to dark mode'}
		title={themeStore.resolved === 'dark' ? 'Switch to light mode' : 'Switch to dark mode'}
	>
		{#if themeStore.resolved === 'dark'}
			<Sun size={15} />
		{:else}
			<Moon size={15} />
		{/if}
	</button>

	<div class="w-full max-w-sm space-y-6">
		<!-- Brand Header -->
		<div class="text-center space-y-2">
			<div
				class="mx-auto flex size-11 items-center justify-center rounded-xl border shadow-sm"
				style="background: #0B1324; color: #FFFFFF; border-color: var(--border-strong);"
			>
				<BrandLogo size={30} />
			</div>
			<h1 class="text-xl font-semibold tracking-tight">Sign in to vPanel</h1>
		</div>

		<div class="vp-card p-6 space-y-5">
			{#if step === 'credentials'}
				<form class="space-y-4" onsubmit={handleCredentials}>
					<div class="space-y-1.5">
						<label for="login-user" class="block text-xs font-medium">Username</label>
						<input
							id="login-user"
							type="text"
							autocomplete="username"
							placeholder="admin"
							class="vp-input w-full"
							required
							bind:value={username}
						/>
					</div>
					<div class="space-y-1.5">
						<label for="login-pass" class="block text-xs font-medium">Password</label>
						<div class="relative">
							<input
								id="login-pass"
								type={showPassword ? 'text' : 'password'}
								autocomplete="current-password"
								placeholder="••••••••"
								class="vp-input w-full pr-9"
								required
								bind:value={password}
							/>
							<button
								type="button"
								class="absolute right-2.5 top-1/2 -translate-y-1/2 p-1 rounded-md transition-colors"
								style="color: var(--text-muted);"
								aria-label={showPassword ? 'Hide password' : 'Show password'}
								onclick={() => (showPassword = !showPassword)}
							>
								{#if showPassword}
									<EyeOff size={15} />
								{:else}
									<Eye size={15} />
								{/if}
							</button>
						</div>
					</div>
					{#if errorMsg}
						<p class="text-xs" style="color: var(--danger);">{errorMsg}</p>
					{/if}
					<button
						type="submit"
						class="vp-btn vp-btn-primary w-full justify-center py-2.5"
						disabled={submitting}
					>
						{submitting ? 'Signing in…' : 'Sign In'}
					</button>
				</form>

				{#if showPasskeyOption}
					<div class="relative flex items-center justify-center">
						<div class="w-full border-t" style="border-color: var(--border-subtle);"></div>
						<span
							class="px-3 text-[11px] font-medium whitespace-nowrap"
							style="background: var(--bg-surface); color: var(--text-muted);"
						>
							or
						</span>
						<div class="w-full border-t" style="border-color: var(--border-subtle);"></div>
					</div>

					<button
						type="button"
						class="vp-btn vp-btn-secondary w-full justify-center py-2.5"
						disabled={passkeySubmitting}
						onclick={() => void handlePasskeyLogin()}
					>
						<Fingerprint size={15} />
						{passkeySubmitting ? 'Waiting for passkey…' : 'Sign in with Passkey'}
					</button>
				{/if}
			{:else}
				<form class="space-y-4" onsubmit={handleTotpVerify}>
					<div
						class="rounded-xl border p-3.5 text-xs space-y-1"
						style="background: var(--bg-surface-subtle); border-color: var(--border-subtle);"
					>
						<p class="font-semibold flex items-center gap-1.5">
							<KeyRound size={13} style="color: var(--accent);" />
							Two-Factor Authentication
						</p>
						<p style="color: var(--text-secondary);">
							Enter the 6-digit code from your authenticator app for <strong class="font-mono">{username}</strong>.
						</p>
					</div>

					<div class="space-y-1.5">
						<label for="login-totp" class="block text-xs font-medium">Verification Code</label>
						<!-- svelte-ignore a11y_autofocus -->
						<input
							id="login-totp"
							type="text"
							inputmode="numeric"
							maxlength="6"
							placeholder="000000"
							class="vp-input w-full text-center font-mono text-lg tracking-[0.35em]"
							autofocus
							required
							bind:value={totpCode}
						/>
					</div>
					{#if errorMsg}
						<p class="text-xs" style="color: var(--danger);">{errorMsg}</p>
					{/if}
					<div class="flex gap-2">
						<button
							type="button"
							class="vp-btn vp-btn-secondary"
							onclick={() => {
								step = 'credentials';
								errorMsg = '';
							}}
						>
							Back
						</button>
						<button
							type="submit"
							class="vp-btn vp-btn-primary flex-1 justify-center"
							disabled={submitting}
						>
							{submitting ? 'Verifying…' : 'Sign In'}
						</button>
					</div>
				</form>
			{/if}
		</div>

		<div class="text-center text-xs" style="color: var(--text-muted);">
			<a href="/portal/login" class="hover:underline" style="color: var(--text-secondary);">
				Hosting customer? Sign in to Customer Portal
			</a>
		</div>
	</div>
</div>
