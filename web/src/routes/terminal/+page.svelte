<script lang="ts">
	import { connectLiveTerminalWs } from '#lib/api/client';
	import Badge from '#lib/components/ui/Badge.svelte';
	import { t } from '#lib/i18n/index.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { CornerDownLeft, RotateCcw, Terminal as TerminalIcon } from '@lucide/svelte';
	import { onDestroy } from 'svelte';

	interface TerminalLine {
		id: string;
		type: 'cmd' | 'out' | 'sys' | 'err';
		text: string;
	}

	let cwd = $state('/home/deploy');
	let commandInput = $state('');
	let history = $state<string[]>([]);
	let historyIdx = $state(-1);
	let scrollBox: HTMLDivElement | undefined = $state();
	let inputEl: HTMLInputElement | undefined = $state();
	let ptyConnected = $state(false);
	let ptyWs: WebSocket | null = null;

	function stripAnsi(input: string): string {
		// eslint-disable-next-line no-control-regex
		return input.replace(/\u001b\[[0-9;?]*[ -/]*[@-~]/g, '').replace(/\u001b\][^\u0007]*\u0007/g, '');
	}

	function openLivePty() {
		if (panelStore.backendMode !== 'live' || panelStore.liveApiBase === null) return;
		ptyWs?.close();
		ptyWs = connectLiveTerminalWs(
			panelStore.liveApiBase,
			(chunk) => {
				const clean = stripAnsi(chunk);
				if (clean.length > 0) {
					appendLines([{ type: 'out', text: clean }]);
				}
			},
			() => {
				ptyConnected = false;
				ptyWs = null;
			}
		);
		if (ptyWs) {
			ptyWs.onopen = () => {
				ptyConnected = true;
				appendLines([
					{
						type: 'sys',
						text: `[Live Linux PTY connected via /ws/v1/terminal on ${panelStore.system.hostname}]`
					}
				]);
			};
		}
	}

	$effect(() => {
		if (panelStore.backendMode === 'live' && panelStore.liveApiBase !== null && !ptyWs) {
			openLivePty();
		}
	});

	onDestroy(() => {
		ptyWs?.close();
		ptyWs = null;
	});

	let lines = $state<TerminalLine[]>([
		{ id: 'init-1', type: 'sys', text: t('terminal.welcome1') },
		{ id: 'init-2', type: 'sys', text: t('terminal.welcome2') }
	]);

	const quickCommands = [
		'help',
		'vpanel plugins',
		'vpanel servers',
		'uname -a',
		'free -h',
		'df -h',
		'systemctl status',
		'ls /etc/vpanel',
		'clear'
	];

	function appendLines(items: Array<{ type: TerminalLine['type']; text: string }>) {
		const base = Date.now();
		lines = [
			...lines,
			...items.map((item, i) => ({
				id: `${base}-${i}-${Math.random().toString(36).slice(2, 6)}`,
				...item
			}))
		];
		queueMicrotask(() => {
			if (scrollBox) scrollBox.scrollTop = scrollBox.scrollHeight;
		});
	}

	function runCommand(raw: string) {
		const cmd = raw.trim();
		if (!cmd) return;

		history = [cmd, ...history].slice(0, 40);
		historyIdx = -1;
		commandInput = '';

		// If connected to real Linux PTY via Rust WebSocket, forward directly!
		if (ptyConnected && ptyWs && ptyWs.readyState === WebSocket.OPEN) {
			if (cmd === 'clear') {
				lines = [];
			}
			ptyWs.send(JSON.stringify({ type: 'input', data: `${cmd}\n` }));
			return;
		}

		appendLines([{ type: 'cmd', text: `root@${panelStore.system.hostname}:${cwd}# ${cmd}` }]);

		const [bin, ...args] = cmd.split(/\s+/);

		switch (bin) {
			case 'clear':
				lines = [];
				return;

			case 'help':
				appendLines([
					{
						type: 'out',
						text: [
							'Available simulated commands:',
							'  vpanel plugins       List installed plugins & disk footprint on active server',
							'  vpanel servers       List all connected VPS nodes in this fleet',
							'  uname -a             Kernel & host architecture info',
							'  uptime               System uptime and load average',
							'  free -h              Current RAM usage',
							'  df -h                NVMe disk usage',
							'  systemctl status     Summary of active systemd units',
							'  ls [path]            List directory entries in mock filesystem',
							'  cat <path>           Print text file contents',
							'  whoami / pwd         Current user & working directory',
							'  clear                Clear terminal output'
						].join('\n')
					}
				]);
				return;

			case 'whoami':
				appendLines([{ type: 'out', text: `root (session: supardi @ ${panelStore.system.hostname})` }]);
				return;

			case 'pwd':
				appendLines([{ type: 'out', text: cwd }]);
				return;

			case 'uname':
				appendLines([
					{
						type: 'out',
						text: `Linux ${panelStore.system.hostname} ${panelStore.system.kernel} #51-Ubuntu SMP PREEMPT_DYNAMIC ${panelStore.system.arch} GNU/Linux`
					}
				]);
				return;

			case 'uptime': {
				const days = Math.floor(panelStore.system.uptimeSeconds / 86400);
				const hours = Math.floor((panelStore.system.uptimeSeconds % 86400) / 3600);
				appendLines([
					{
						type: 'out',
						text: ` up ${days} days, ${hours} hours,  1 user,  load average: ${panelStore.metrics.loadAvg.join(', ')}`
					}
				]);
				return;
			}

			case 'free': {
				const total = panelStore.system.totalMemoryGb;
				const used = panelStore.metrics.ramUsedGb;
				const free = Number((total - used).toFixed(2));
				appendLines([
					{
						type: 'out',
						text: [
							'               total        used        free      shared  buff/cache   available',
							`Mem:           ${total.toFixed(1)}Gi      ${used.toFixed(2)}Gi      ${free.toFixed(2)}Gi       0.1Gi       1.2Gi      ${(free + 0.8).toFixed(2)}Gi`,
							'Swap:          2.0Gi       0.0Gi       2.0Gi'
						].join('\n')
					}
				]);
				return;
			}

			case 'df': {
				const used = panelStore.metrics.diskUsedGb;
				const total = panelStore.system.totalDiskGb;
				const avail = (total - used).toFixed(1);
				appendLines([
					{
						type: 'out',
						text: [
							'Filesystem      Size  Used Avail Use% Mounted on',
							`/dev/nvme0n1p1  ${total}G   ${used}G  ${avail}G  ${panelStore.metrics.diskPercent}% /`,
							'tmpfs           4.0G   12M  4.0G   1% /run'
						].join('\n')
					}
				]);
				return;
			}

			case 'vpanel': {
				if (args[0] === 'plugins') {
					const rows = panelStore.plugins.map(
						(p) =>
							`  ${p.id.padEnd(18)} v${p.version.padEnd(8)} ${
								p.status === 'installed'
									? p.enabled
										? 'ENABLED '
										: 'DISABLED'
									: 'REMOTE  '
							}  ${String(p.installedSizeMb).padStart(5)} MB`
					);
					appendLines([
						{
							type: 'out',
							text: [
								`Node: ${panelStore.system.hostname} | Core ${panelStore.system.coreVersion} (${panelStore.system.coreBinaryMb} MB binary, ${panelStore.system.coreMemoryMb} MB RAM)`,
								'ID                 VERSION   STATE      DISK',
								...rows
							].join('\n')
						}
					]);
					return;
				}
				if (args[0] === 'servers') {
					const rows = panelStore.servers.map(
						(s) =>
							`  ${s.id === panelStore.activeServerId ? '*' : ' '} ${s.system.hostname.padEnd(26)} ${s.system.ipv4.padEnd(16)} ${s.status.toUpperCase().padEnd(8)} ${s.system.region}`
					);
					appendLines([
						{
							type: 'out',
							text: ['  HOSTNAME                   IP               STATUS   REGION', ...rows].join('\n')
						}
					]);
					return;
				}
				appendLines([{ type: 'out', text: 'Usage: vpanel plugins | vpanel servers' }]);
				return;
			}

			case 'systemctl': {
				const rows = panelStore.services.map(
					(s) =>
						`  ${s.status === 'active' ? '●' : '○'} ${s.name.padEnd(26)} ${s.status.padEnd(10)} ${s.memoryMb} MB`
				);
				appendLines([{ type: 'out', text: rows.join('\n') }]);
				return;
			}

			case 'ls': {
				const target = args[0] ? (args[0].startsWith('/') ? args[0] : `${cwd}/${args[0]}`) : cwd;
				const normalized = target.length > 1 ? target.replace(/\/+$/, '') : '/';
				const children = panelStore.files.filter((f) => f.parent === normalized);
				if (children.length === 0) {
					appendLines([
						{ type: 'err', text: `ls: cannot access '${normalized}': No such directory or empty` }
					]);
				} else {
					const list = children
						.map(
							(f) =>
								`${f.permissions}  ${f.owner.padEnd(12)} ${String(f.sizeBytes).padStart(7)}  ${f.name}${f.type === 'dir' ? '/' : ''}`
						)
						.join('\n');
					appendLines([{ type: 'out', text: list }]);
				}
				return;
			}

			case 'cat': {
				const target = args[0];
				if (!target) {
					appendLines([{ type: 'err', text: 'cat: missing file operand' }]);
					return;
				}
				const file = panelStore.files.find((f) => f.path === target && f.type === 'file');
				if (!file) {
					appendLines([{ type: 'err', text: `cat: ${target}: No such file` }]);
				} else {
					appendLines([{ type: 'out', text: file.content ?? '(empty)' }]);
				}
				return;
			}

			default:
				appendLines([
					{
						type: 'err',
						text: `bash: ${bin}: command not found in mock mode. Type "help" for available commands.`
					}
				]);
		}
	}

	function handleKeydown(e: KeyboardEvent) {
		if (e.key === 'ArrowUp') {
			e.preventDefault();
			if (history.length === 0) return;
			historyIdx = Math.min(history.length - 1, historyIdx + 1);
			commandInput = history[historyIdx] ?? '';
		} else if (e.key === 'ArrowDown') {
			e.preventDefault();
			if (historyIdx <= 0) {
				historyIdx = -1;
				commandInput = '';
			} else {
				historyIdx -= 1;
				commandInput = history[historyIdx] ?? '';
			}
		}
	}
</script>

<div class="space-y-4">
	<div class="flex flex-col justify-between gap-3 sm:flex-row sm:items-center">
		<div>
			<div class="flex items-center gap-2">
				<h2 class="text-lg font-semibold tracking-tight">{t('terminal.title')}</h2>
				{#if ptyConnected}
					<Badge tone="ok" dot>Live Linux PTY</Badge>
				{:else}
					<Badge tone="ok" dot>{t('terminal.badge')}</Badge>
				{/if}
			</div>
			<p class="mt-0.5 text-xs" style="color: var(--text-secondary);">
				{t('terminal.subtitle')}
			</p>
		</div>

		<div class="flex items-center gap-2 self-start">
			{#if ptyConnected}
				<button
					type="button"
					class="vp-btn vp-btn-secondary"
					onclick={() => {
						ptyWs?.send(JSON.stringify({ type: 'input', data: '\x03' }));
						inputEl?.focus();
					}}
				>
					Ctrl+C
				</button>
			{/if}
			<button
				type="button"
				class="vp-btn vp-btn-secondary"
				onclick={() => {
					lines = [{ id: `clr-${Date.now()}`, type: 'sys', text: t('terminal.resetNotice') }];
					if (panelStore.backendMode === 'live') openLivePty();
					inputEl?.focus();
				}}
			>
				<RotateCcw size={14} />
				{t('terminal.resetSession')}
			</button>
		</div>
	</div>

	<!-- Quick Commands -->
	<div class="flex flex-wrap items-center gap-1.5">
		<span class="mr-1 text-xs" style="color: var(--text-muted);">{t('terminal.quick')}</span>
		{#each quickCommands as q (q)}
			<button
				type="button"
				class="rounded-md border px-2.5 py-1 font-mono text-xs transition-colors"
				style="background: var(--bg-surface); border-color: var(--border-subtle); color: var(--text-secondary);"
				onclick={() => {
					runCommand(q);
					inputEl?.focus();
				}}
			>
				{q}
			</button>
		{/each}
	</div>

	<!-- Terminal Window (dark color-scheme independent of page theme) -->
	<section
		aria-label="Console Terminal"
		class="overflow-hidden rounded-xl border shadow-md"
		style="background: var(--bg-terminal); border-color: #27272a; color: #e4e4e7; color-scheme: dark;"
	>
		<div
			class="flex items-center justify-between border-b px-4 py-2.5 text-xs"
			style="border-color: #27272a; background: #111113;"
		>
			<div class="flex items-center gap-2">
				<span class="size-2.5 rounded-full bg-red-500/80"></span>
				<span class="size-2.5 rounded-full bg-amber-400/80"></span>
				<span class="size-2.5 rounded-full bg-emerald-500/80"></span>
				<span class="ml-2 inline-flex items-center gap-1.5 font-mono text-zinc-400">
					<TerminalIcon size={13} />
					root@{panelStore.system.hostname} — bash
				</span>
			</div>
			<span class="font-mono text-[11px] text-zinc-500">UTF-8 · 80x24</span>
		</div>

		<div
			bind:this={scrollBox}
			class="h-[440px] space-y-1.5 overflow-y-auto p-4 font-mono text-[13px] leading-relaxed"
			onclick={() => inputEl?.focus()}
			role="presentation"
		>
			{#each lines as line (line.id)}
				<pre
					class={[
						'whitespace-pre-wrap break-words',
						line.type === 'cmd' && 'text-emerald-400',
						line.type === 'out' && 'text-zinc-200',
						line.type === 'sys' && 'text-zinc-500',
						line.type === 'err' && 'text-rose-400'
					]}>{line.text}</pre>
			{/each}
		</div>

		<form
			class="flex items-center gap-2 border-t px-4 py-3 font-mono text-[13px]"
			style="border-color: #27272a; background: #0d0d10;"
			onsubmit={(e) => {
				e.preventDefault();
				runCommand(commandInput);
			}}
		>
			<span class="shrink-0 text-emerald-400">root@{panelStore.system.hostname}:{cwd}#</span>
			<input
				bind:this={inputEl}
				bind:value={commandInput}
				onkeydown={handleKeydown}
				type="text"
				autocomplete="off"
				spellcheck="false"
				placeholder={t('terminal.inputPlaceholder')}
				aria-label={t('terminal.inputAria')}
				class="min-w-0 flex-1 bg-transparent text-zinc-100 placeholder:text-zinc-600 focus:outline-none"
			/>
			<button
				type="submit"
				class="inline-flex items-center gap-1 rounded-md border border-zinc-700 bg-zinc-800 px-2.5 py-1 text-xs text-zinc-200 hover:bg-zinc-700"
			>
				<span>{t('common.run')}</span>
				<CornerDownLeft size={12} />
			</button>
		</form>
	</section>
</div>
