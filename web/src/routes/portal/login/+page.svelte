<script lang="ts">
	import { goto } from '$app/navigation';
	import {
		fetchLivePortalMe,
		forgotLivePortalPassword,
		loginLivePortal,
		resolveLiveApiBase
	} from '#lib/api/client';
	import Modal from '#lib/components/ui/Modal.svelte';
	import BrandLogo from '#lib/components/ui/BrandLogo.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { themeStore } from '#lib/stores/theme.svelte';
	import { toastStore } from '#lib/stores/toast.svelte';
	import { Copy, Eye, EyeOff, KeyRound, Moon, ShieldAlert, Sun } from '@lucide/svelte';

	let identifier = $state('');
	let password = $state('');
	let showPassword = $state(false);
	let errorMsg = $state('');
	let submitting = $state(false);
	let livePortalDetected = $state(false);
	let liveServerHost = $state<string | null>(null);
	let livePortalPort = $state<number | null>(null);

	let forgotOpen = $state(false);
	let forgotUser = $state('');
	let resetResult = $state<{ delivery: 'email' | 'manual-link'; resetUrl: string; via: string } | null>(
		null
	);

	let livePortalBase = $state<string | null>(null);

	$effect(() => {
		const base = resolveLiveApiBase();
		if (base === null) return;
		let cancelled = false;
		void fetchLivePortalMe(base).then((me) => {
			if (cancelled || !me) return;
			livePortalBase = base;
			livePortalDetected = true;
			liveServerHost = me.serverHostname;
			livePortalPort = me.portalPort;
			if (me.authenticated) {
				void goto('/portal');
			}
		});
		return () => {
			cancelled = true;
		};
	});

	async function handleLogin(e: SubmitEvent) {
		e.preventDefault();
		errorMsg = '';

		if (livePortalDetected && livePortalBase !== null) {
			submitting = true;
			const res = await loginLivePortal(identifier.trim(), password, livePortalBase);
			submitting = false;
			if (!res.ok || !res.tenant) {
				errorMsg = res.message;
				return;
			}
			toastStore.push(`Welcome back, ${res.tenant.username}`, {
				description: `Signed in to isolated Customer Portal (${res.tenant.primaryDomain}).`,
				tone: 'ok'
			});
			await goto('/portal');
			return;
		}

		const q = identifier.trim().toLowerCase();
		const matched = panelStore.hosting.tenants.find(
			(t) =>
				t.username.toLowerCase() === q ||
				t.ownerEmail.toLowerCase() === q ||
				t.primaryDomain.toLowerCase() === q
		);

		if (!matched) {
			errorMsg = 'Hosting account not found. Try a demo account below (e.g. tokobagus or kopikita).';
			return;
		}
		if (matched.status === 'suspended') {
			errorMsg = `Account "${matched.username}" is suspended: ${matched.suspendReason ?? 'Please contact billing support.'}`;
			return;
		}

		panelStore.recordPortalLogin(matched.username, false);
		toastStore.push(`Welcome back, ${matched.username}`, {
			description: `Signed in to isolated Customer Portal (${matched.primaryDomain}).`,
			tone: 'ok'
		});
		await goto(`/portal?tenant=${encodeURIComponent(matched.username)}`);
	}

	async function handleForgot(e: SubmitEvent) {
		e.preventDefault();
		if (livePortalDetected && livePortalBase !== null) {
			const res = await forgotLivePortalPassword(forgotUser.trim(), livePortalBase);
			if (!res.ok || !res.resetUrl) {
				toastStore.push(res.message, { tone: 'warn' });
				return;
			}
			const origin = typeof window !== 'undefined' ? window.location.origin : '';
			resetResult = {
				delivery: res.delivery ?? 'manual-link',
				resetUrl: res.resetUrl.startsWith('http') ? res.resetUrl : `${origin}${res.resetUrl}`,
				via: res.via ?? 'SQLite Portal Token'
			};
			return;
		}

		const q = forgotUser.trim().toLowerCase();
		const matched = panelStore.hosting.tenants.find(
			(t) => t.username.toLowerCase() === q || t.ownerEmail.toLowerCase() === q
		);
		if (!matched) {
			toastStore.push('Account not found', { tone: 'warn' });
			return;
		}
		resetResult = panelStore.resetHostingTenantPassword(matched.id);
	}

	async function copyReset() {
		if (!resetResult) return;
		try {
			await navigator.clipboard.writeText(resetResult.resetUrl);
		} catch {
			// headless
		}
		toastStore.push('Reset link copied', { tone: 'ok' });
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
		<!-- White-Label Hosting Brand -->
		<div class="text-center space-y-2">
			<div
				class="mx-auto flex size-11 items-center justify-center rounded-xl border shadow-sm"
				style="background: #0B1324; color: #FFFFFF; border-color: var(--border-strong);"
			>
				<BrandLogo size={30} />
			</div>
			<h1 class="text-xl font-semibold tracking-tight">Customer Portal</h1>
		</div>

		<div class="vp-card p-6 space-y-5">
			<form class="space-y-4" onsubmit={handleLogin}>
				<div class="space-y-1.5">
					<label for="portal-user" class="block text-xs font-medium">
						Username, Domain, or Email
					</label>
					<input
						id="portal-user"
						type="text"
						autocomplete="username"
						placeholder="you@domain.com"
						class="vp-input w-full"
						required
						bind:value={identifier}
					/>
				</div>

				<div class="space-y-1.5">
					<div class="flex items-center justify-between">
						<label for="portal-pass" class="block text-xs font-medium">Password</label>
						<button
							type="button"
							class="text-[11px] font-medium hover:underline"
							style="color: var(--accent);"
							onclick={() => {
								forgotUser = identifier;
								resetResult = null;
								forgotOpen = true;
							}}
						>
							Forgot password?
						</button>
					</div>
					<div class="relative">
						<input
							id="portal-pass"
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
					<div
						class="rounded-xl p-3 flex items-start gap-2 text-xs"
						style="background: var(--danger-soft); color: var(--danger);"
					>
						<ShieldAlert size={15} class="mt-0.5 shrink-0" />
						<span>{errorMsg}</span>
					</div>
				{/if}

				<button
					type="submit"
					disabled={submitting}
					class="vp-btn vp-btn-primary w-full justify-center py-2.5"
				>
					{submitting ? 'Signing in…' : 'Sign In'}
				</button>
			</form>

			<!-- Quick Demo Customer Switcher (only shown in standalone Mock Mode) -->
			{#if !livePortalDetected && panelStore.backendMode === 'mock'}
				<div class="border-t pt-4 space-y-2" style="border-color: var(--border-subtle);">
					<p class="text-[11px] font-medium" style="color: var(--text-muted);">
						Demo Customer Accounts (click to fill):
					</p>
					<div class="flex flex-wrap gap-1.5">
						{#each panelStore.hosting.tenants as t (t.id)}
							<button
								type="button"
								class="vp-btn vp-btn-secondary py-1 text-[11px] font-mono"
								onclick={() => {
									identifier = t.username;
									password = 'demo-password';
									errorMsg = '';
								}}
							>
								{t.username}
								<span style="color: var(--text-muted);">
									({t.status === 'suspended' ? 'Suspended' : t.isReseller ? 'Reseller' : t.packageId.replace('pkg-', '')})
								</span>
							</button>
						{/each}
					</div>
				</div>
			{/if}
		</div>

		<div class="text-center text-xs" style="color: var(--text-muted);">
			<a href="/login" class="hover:underline" style="color: var(--text-secondary);">
				Server Administrator? Sign in to Admin Panel
			</a>
		</div>
	</div>
</div>

<!-- Forgot Password Modal -->
<Modal
	open={forgotOpen}
	title="Reset Hosting Account Password"
	subtitle="Uses the server's centralized System Outbound Mailer (or generates a manual link in mock mode)."
	onclose={() => (forgotOpen = false)}
>
	<form id="portal-forgot-form" class="space-y-4" onsubmit={handleForgot}>
		<label class="block space-y-1 text-xs font-medium">
			<span>Account Username or Registered Email</span>
			<input type="text" required class="vp-input w-full font-mono" bind:value={forgotUser} />
		</label>

		{#if resetResult}
			<div class="vp-card-subtle p-3.5 space-y-2 text-xs">
				<p class="font-semibold">
					{resetResult.delivery === 'email'
						? `Reset email sent via ${resetResult.via}`
						: 'System SMTP disabled — copy one-time reset link:'}
				</p>
				<div class="flex items-center gap-2">
					<input type="text" readonly class="vp-input flex-1 font-mono text-[11px]" value={resetResult.resetUrl} />
					<button type="button" class="vp-btn vp-btn-secondary shrink-0 text-xs" onclick={() => void copyReset()}>
						<Copy size={12} />
						Copy
					</button>
				</div>
			</div>
		{/if}
	</form>
	{#snippet footer()}
		<button type="button" class="vp-btn vp-btn-secondary" onclick={() => (forgotOpen = false)}>
			Close
		</button>
		<button type="submit" form="portal-forgot-form" class="vp-btn vp-btn-primary">
			<KeyRound size={13} />
			Request Reset Link
		</button>
	{/snippet}
</Modal>
