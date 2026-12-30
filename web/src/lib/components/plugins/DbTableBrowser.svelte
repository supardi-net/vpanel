<script lang="ts">
	import { page } from '$app/state';
	import {
		fetchLiveDbTableRows,
		fetchLiveDbTableSchema,
		fetchLiveDbTables,
		fetchLivePortalDbTableRows,
		fetchLivePortalDbTableSchema,
		fetchLivePortalDbTables,
		importLiveDbSql,
		importLivePortalDbSql,
		runLiveDbSqlQuery,
		runLivePortalDbSqlQuery,
		type DbBrowserPluginId,
		type DbColumnInfo,
		type DbIndexInfo,
		type DbSqlQueryResponse,
		type DbTableInfo
	} from '#lib/api/client';
	import Badge from '#lib/components/ui/Badge.svelte';
	import { confirmStore } from '#lib/stores/confirm.svelte';
	import { panelStore } from '#lib/stores/panel.svelte';
	import { toastStore } from '#lib/stores/toast.svelte';
	import {
		AlertTriangle,
		ChevronLeft,
		ChevronRight,
		Clock,
		Columns3,
		Copy,
		Database,
		FileUp,
		Play,
		RefreshCw,
		Search,
		ShieldCheck,
		Table2,
		Terminal
	} from '@lucide/svelte';

	interface Props {
		pluginId: DbBrowserPluginId;
		engineLabel: string;
		databases: string[];
		apiMode?: 'admin' | 'portal';
		portalBase?: string | null;
		initialDb?: string;
	}

	let {
		pluginId,
		engineLabel,
		databases,
		apiMode = 'admin',
		portalBase = null,
		initialDb = ''
	}: Props = $props();

	type ActiveTab = 'rows' | 'schema' | 'sql' | 'import';

	let selectedDb = $state('');
	let tables = $state<DbTableInfo[]>([]);
	let tableFilter = $state('');
	let selectedTable = $state('');
	let activeTab = $state<ActiveTab>('rows');

	let loadingTables = $state(false);
	let tablesError = $state<string | null>(null);

	// Rows state
	let loadingRows = $state(false);
	let rowsError = $state<string | null>(null);
	let rowColumns = $state<string[]>([]);
	let rows = $state<string[][]>([]);
	let totalRows = $state(0);
	let rowLimit = $state(50);
	let rowOffset = $state(0);

	// Schema state
	let loadingSchema = $state(false);
	let schemaError = $state<string | null>(null);
	let schemaColumns = $state<DbColumnInfo[]>([]);
	let schemaIndexes = $state<DbIndexInfo[]>([]);

	// SQL runner state
	let sqlInput = $state('');
	let runningSql = $state(false);
	let sqlResult = $state<DbSqlQueryResponse | null>(null);
	let sqlError = $state<string | null>(null);

	// Import state
	let importFilename = $state('seed.sql');
	let importSqlText = $state('');
	let importing = $state(false);
	let importResultMsg = $state<string | null>(null);
	let importError = $state<string | null>(null);

	const isLive = $derived(
		apiMode === 'portal'
			? portalBase !== null
			: panelStore.backendMode === 'live' && panelStore.liveApiBase !== null
	);

	const filteredTables = $derived(
		tableFilter.trim()
			? tables.filter((tbl) => tbl.name.toLowerCase().includes(tableFilter.trim().toLowerCase()))
			: tables
	);

	const currentPage = $derived(Math.floor(rowOffset / Math.max(rowLimit, 1)) + 1);
	const totalPages = $derived(Math.max(1, Math.ceil(totalRows / Math.max(rowLimit, 1))));
	const hasPrevPage = $derived(rowOffset > 0);
	const hasNextPage = $derived(rowOffset + rowLimit < totalRows);

	function quoteIdent(ident: string): string {
		return pluginId === 'mariadb-db' ? `\`${ident}\`` : `public."${ident}"`;
	}

	function buildMockTables(): DbTableInfo[] {
		const isPg = pluginId === 'postgres-db';
		return [
			{
				name: 'users',
				engine: isPg ? 'table' : 'InnoDB',
				rowsEstimate: 1420,
				sizeKb: 192.5,
				collation: isPg ? 'public' : 'utf8mb4_unicode_ci'
			},
			{
				name: 'orders',
				engine: isPg ? 'table' : 'InnoDB',
				rowsEstimate: 8420,
				sizeKb: 1480.0,
				collation: isPg ? 'public' : 'utf8mb4_unicode_ci'
			},
			{
				name: 'sessions',
				engine: isPg ? 'table' : 'InnoDB',
				rowsEstimate: 312,
				sizeKb: 64.0,
				collation: isPg ? 'public' : 'utf8mb4_unicode_ci'
			}
		];
	}

	function buildMockSchema(table: string): { columns: DbColumnInfo[]; indexes: DbIndexInfo[] } {
		if (table === 'orders') {
			return {
				columns: [
					{ name: 'id', dataType: 'bigint', nullable: false, key: 'PRI', defaultVal: '', extra: 'auto_increment' },
					{ name: 'user_id', dataType: 'bigint', nullable: false, key: 'MUL', defaultVal: '', extra: '' },
					{ name: 'total_cents', dataType: 'integer', nullable: false, key: '', defaultVal: '0', extra: '' },
					{ name: 'status', dataType: 'varchar(32)', nullable: false, key: '', defaultVal: 'paid', extra: '' },
					{ name: 'created_at', dataType: 'timestamp', nullable: false, key: '', defaultVal: 'CURRENT_TIMESTAMP', extra: '' }
				],
				indexes: [
					{ name: 'PRIMARY', column: 'id', unique: true, indexType: 'BTREE' },
					{ name: 'idx_orders_user_id', column: 'user_id', unique: false, indexType: 'BTREE' }
				]
			};
		}
		return {
			columns: [
				{ name: 'id', dataType: 'bigint', nullable: false, key: 'PRI', defaultVal: '', extra: 'auto_increment' },
				{ name: 'email', dataType: 'varchar(255)', nullable: false, key: 'UNI', defaultVal: '', extra: '' },
				{ name: 'role', dataType: 'varchar(32)', nullable: false, key: '', defaultVal: 'member', extra: '' },
				{ name: 'created_at', dataType: 'timestamp', nullable: false, key: '', defaultVal: 'CURRENT_TIMESTAMP', extra: '' }
			],
			indexes: [
				{ name: 'PRIMARY', column: 'id', unique: true, indexType: 'BTREE' },
				{ name: 'idx_users_email', column: 'email', unique: true, indexType: 'BTREE' }
			]
		};
	}

	function buildMockRows(table: string): { columns: string[]; rows: string[][]; total: number } {
		if (table === 'orders') {
			return {
				columns: ['id', 'user_id', 'total_cents', 'status', 'created_at'],
				rows: [
					['1001', '1', '4900', 'paid', '2026-12-28 08:12:04'],
					['1002', '2', '12900', 'paid', '2026-12-29 14:35:19'],
					['1003', '1', '2500', 'pending', '2026-12-30 09:05:41']
				],
				total: 3
			};
		}
		return {
			columns: ['id', 'email', 'role', 'created_at'],
			rows: [
				['1', 'admin@vpanel.test', 'owner', '2026-12-20 10:00:00'],
				['2', 'ops@vpanel.test', 'developer', '2026-12-24 16:42:11'],
				['3', 'billing@vpanel.test', 'viewer', '2026-12-29 11:18:22']
			],
			total: 3
		};
	}

	async function loadTables(db: string) {
		if (!db) {
			tables = [];
			selectedTable = '';
			return;
		}
		loadingTables = true;
		tablesError = null;
		if (isLive) {
			const res =
				apiMode === 'portal' && portalBase !== null
					? await fetchLivePortalDbTables(portalBase, db)
					: await fetchLiveDbTables(
							pluginId,
							panelStore.liveApiBase!,
							db,
							panelStore.liveNodeId()
						);
			loadingTables = false;
			if (!res.ok) {
				tablesError = res.message ?? 'Failed to list tables';
				tables = [];
				selectedTable = '';
				return;
			}
			tables = res.tables;
		} else {
			loadingTables = false;
			tables = buildMockTables();
		}

		if (tables.length > 0) {
			const keep = tables.some((t) => t.name === selectedTable);
			const nextTable = keep ? selectedTable : tables[0].name;
			await selectTable(nextTable, db);
		} else {
			selectedTable = '';
			rowColumns = [];
			rows = [];
			totalRows = 0;
			schemaColumns = [];
			schemaIndexes = [];
		}
	}

	async function selectTable(table: string, dbOverride?: string) {
		const db = dbOverride ?? selectedDb;
		selectedTable = table;
		rowOffset = 0;
		if (!sqlInput.trim()) {
			sqlInput = `SELECT * FROM ${quoteIdent(table)} LIMIT 25;`;
		}
		await Promise.all([loadTableRows(db, table, rowLimit, 0), loadTableSchema(db, table)]);
	}

	async function loadTableRows(db: string, table: string, limit: number, offset: number) {
		if (!db || !table) return;
		loadingRows = true;
		rowsError = null;
		if (isLive) {
			const res =
				apiMode === 'portal' && portalBase !== null
					? await fetchLivePortalDbTableRows(portalBase, db, table, limit, offset)
					: await fetchLiveDbTableRows(
							pluginId,
							panelStore.liveApiBase!,
							db,
							table,
							limit,
							offset,
							panelStore.liveNodeId()
						);
			loadingRows = false;
			if (!res.ok) {
				rowsError = res.message ?? 'Failed to browse rows';
				rowColumns = [];
				rows = [];
				totalRows = 0;
				return;
			}
			rowColumns = res.columns;
			rows = res.rows;
			totalRows = res.totalRows;
			rowLimit = res.limit;
			rowOffset = res.offset;
			return;
		}
		loadingRows = false;
		const mock = buildMockRows(table);
		rowColumns = mock.columns;
		rows = mock.rows.slice(offset, offset + limit);
		totalRows = mock.total;
	}

	async function loadTableSchema(db: string, table: string) {
		if (!db || !table) return;
		loadingSchema = true;
		schemaError = null;
		if (isLive) {
			const res =
				apiMode === 'portal' && portalBase !== null
					? await fetchLivePortalDbTableSchema(portalBase, db, table)
					: await fetchLiveDbTableSchema(
							pluginId,
							panelStore.liveApiBase!,
							db,
							table,
							panelStore.liveNodeId()
						);
			loadingSchema = false;
			if (!res.ok) {
				schemaError = res.message ?? 'Failed to inspect schema';
				schemaColumns = [];
				schemaIndexes = [];
				return;
			}
			schemaColumns = res.columns;
			schemaIndexes = res.indexes;
			return;
		}
		loadingSchema = false;
		const mock = buildMockSchema(table);
		schemaColumns = mock.columns;
		schemaIndexes = mock.indexes;
	}

	async function handleDbChange(nextDb: string) {
		selectedDb = nextDb;
		selectedTable = '';
		sqlResult = null;
		sqlError = null;
		importResultMsg = null;
		importError = null;
		await loadTables(nextDb);
	}

	async function handlePageChange(nextOffset: number) {
		const clamped = Math.max(0, nextOffset);
		rowOffset = clamped;
		await loadTableRows(selectedDb, selectedTable, rowLimit, clamped);
	}

	async function handleLimitChange(nextLimit: number) {
		rowLimit = nextLimit;
		rowOffset = 0;
		await loadTableRows(selectedDb, selectedTable, nextLimit, 0);
	}

	function openTableInSqlRunner() {
		if (!selectedTable) return;
		sqlInput = `SELECT * FROM ${quoteIdent(selectedTable)} LIMIT 50;`;
		activeTab = 'sql';
	}

	function applyQuickSnippet(kind: 'select' | 'tables' | 'count') {
		if (kind === 'select' && selectedTable) {
			sqlInput = `SELECT * FROM ${quoteIdent(selectedTable)} LIMIT 25;`;
		} else if (kind === 'count' && selectedTable) {
			sqlInput = `SELECT COUNT(*) AS total_rows FROM ${quoteIdent(selectedTable)};`;
		} else if (pluginId === 'mariadb-db') {
			sqlInput = 'SHOW TABLES;';
		} else {
			sqlInput = "SELECT tablename, tableowner FROM pg_tables WHERE schemaname = 'public' ORDER BY tablename;";
		}
	}

	async function executeSql() {
		if (!selectedDb || !sqlInput.trim()) return;
		runningSql = true;
		sqlError = null;
		sqlResult = null;
		if (isLive) {
			const res =
				apiMode === 'portal' && portalBase !== null
					? await runLivePortalDbSqlQuery(portalBase, selectedDb, sqlInput)
					: await runLiveDbSqlQuery(
							pluginId,
							panelStore.liveApiBase!,
							selectedDb,
							sqlInput,
							panelStore.liveNodeId()
						);
			runningSql = false;
			if (!res.ok) {
				sqlError = res.message;
				return;
			}
			sqlResult = res;
			// Refresh table list in case user ran CREATE/DROP TABLE
			const upper = sqlInput.toUpperCase();
			if (upper.includes('CREATE ') || upper.includes('DROP ') || upper.includes('ALTER ')) {
				await loadTables(selectedDb);
			}
			return;
		}
		runningSql = false;
		const mock = buildMockRows(selectedTable || 'users');
		sqlResult = {
			ok: true,
			database: selectedDb,
			durationMs: 4,
			columns: mock.columns,
			rows: mock.rows,
			rowCount: mock.rows.length,
			message: `Returned ${mock.rows.length} row(s) in 4 ms (offline preview)`
		};
	}

	function handleSqlKeydown(e: KeyboardEvent) {
		if ((e.ctrlKey || e.metaKey) && e.key === 'Enter') {
			e.preventDefault();
			executeSql();
		}
	}

	async function handleSqlFileSelect(e: Event) {
		const input = e.currentTarget as HTMLInputElement;
		const file = input.files?.[0];
		if (!file) return;
		if (file.size > 10 * 1024 * 1024) {
			importError = 'SQL file exceeds the 10 MiB browser import limit. Use CLI dump/restore for larger dumps.';
			return;
		}
		importError = null;
		importFilename = file.name;
		importSqlText = await file.text();
		toastStore.push(`Loaded ${file.name}`, {
			description: `${(file.size / 1024).toFixed(1)} KB ready to import into ${selectedDb}`,
			tone: 'info'
		});
	}

	async function handleRunImport() {
		if (!selectedDb || !importSqlText.trim()) return;
		const ok = await confirmStore.ask({
			title: `Import SQL into "${selectedDb}"?`,
			description: `Executes ${importFilename || 'import.sql'} directly against the selected ${engineLabel} database.`,
			target: `${selectedDb} (${importSqlText.length.toLocaleString()} bytes)`,
			consequence:
				'DDL/DML statements in the SQL script (CREATE, INSERT, DROP, TRUNCATE) will apply immediately.',
			confirmLabel: 'Import SQL Now',
			mode: 'click'
		});
		if (!ok) return;

		importing = true;
		importError = null;
		importResultMsg = null;

		if (isLive) {
			const res =
				apiMode === 'portal' && portalBase !== null
					? await importLivePortalDbSql(
							portalBase,
							selectedDb,
							importSqlText,
							importFilename || 'import.sql'
						)
					: await importLiveDbSql(
							pluginId,
							panelStore.liveApiBase!,
							selectedDb,
							importSqlText,
							importFilename || 'import.sql',
							panelStore.liveNodeId()
						);
			importing = false;
			if (!res.ok) {
				importError = res.message;
				toastStore.push('SQL import failed', { description: res.message, tone: 'danger' });
				return;
			}
			importResultMsg = res.message;
			toastStore.push('SQL import completed', { description: res.message, tone: 'ok' });
			await loadTables(selectedDb);
			return;
		}

		importing = false;
		importResultMsg = `Imported ${importFilename || 'import.sql'} (${importSqlText.length} bytes) into '${selectedDb}' (offline preview)`;
		toastStore.push('SQL import completed', { description: importResultMsg, tone: 'ok' });
	}

	async function copyCell(value: string) {
		try {
			await navigator.clipboard.writeText(value);
			toastStore.push('Copied cell value', { tone: 'ok' });
		} catch {
			// Ignore clipboard permission errors in headless tests
		}
	}

	// Sync initial selected database from initialDb prop, URL query param (?db=...), or databases prop
	$effect(() => {
		const requestedDb = initialDb || page.url.searchParams.get('db') || '';
		if (databases.length === 0) {
			if (selectedDb !== '') {
				selectedDb = '';
				tables = [];
				selectedTable = '';
			}
			return;
		}
		if (initialDb && databases.includes(initialDb) && selectedDb !== initialDb) {
			selectedDb = initialDb;
			void loadTables(initialDb);
			return;
		}
		if (!selectedDb || !databases.includes(selectedDb)) {
			const initial = requestedDb && databases.includes(requestedDb) ? requestedDb : databases[0];
			selectedDb = initial;
			void loadTables(initial);
		}
	});
</script>

<div class="space-y-4">
	<!-- Top Database Picker & Mode Header -->
	<div class="vp-card p-4 flex flex-col gap-3 lg:flex-row lg:items-center lg:justify-between">
		<div class="flex flex-wrap items-center gap-3">
			<div class="flex items-center gap-2">
				<Table2 size={16} style="color: var(--accent);" />
				<h3 class="text-sm font-semibold">{engineLabel} Table Browser &amp; SQL Runner</h3>
			</div>
			<Badge tone={isLive ? 'ok' : 'neutral'} dot>
				{isLive ? 'Live Engine' : 'Offline Preview'}
			</Badge>
		</div>

		<div class="flex flex-wrap items-center gap-2">
			<label class="flex items-center gap-2 text-xs font-medium">
				<span style="color: var(--text-secondary);">Database:</span>
				<select
					class="vp-input py-1.5 font-mono text-xs"
					aria-label="Select database"
					value={selectedDb}
					disabled={databases.length === 0}
					onchange={(e) => handleDbChange((e.currentTarget as HTMLSelectElement).value)}
				>
					{#if databases.length === 0}
						<option value="">No databases available</option>
					{:else}
						{#each databases as db (db)}
							<option value={db}>{db}</option>
						{/each}
					{/if}
				</select>
			</label>
			<button
				type="button"
				class="vp-btn vp-btn-secondary px-2.5 py-1.5 text-xs"
				disabled={!selectedDb || loadingTables}
				onclick={() => loadTables(selectedDb)}
			>
				<RefreshCw size={13} class={loadingTables ? 'animate-spin' : ''} />
				Refresh
			</button>
		</div>
	</div>

	{#if databases.length === 0}
		<div class="vp-card flex flex-col items-center justify-center p-12 text-center">
			<Database size={28} style="color: var(--accent);" />
			<p class="mt-3 text-sm font-semibold">No databases to browse yet</p>
			<p class="mt-1 max-w-md text-xs" style="color: var(--text-secondary);">
				Create a database in the Databases tab first, then return here to inspect tables, browse rows, run SQL queries, or import <code class="font-mono">.sql</code> dumps.
			</p>
		</div>
	{:else}
		<div class="grid grid-cols-1 gap-4 xl:grid-cols-[260px_minmax(0,1fr)]">
			<!-- Left Sidebar: Tables List -->
			<aside class="vp-card p-3 space-y-3 self-start">
				<div class="flex items-center justify-between px-1">
					<span class="text-xs font-semibold uppercase tracking-wider" style="color: var(--text-muted);">
						Tables ({tables.length})
					</span>
					<span class="font-mono text-[11px]" style="color: var(--text-muted);">{selectedDb}</span>
				</div>

				<div class="relative">
					<Search
						size={13}
						class="pointer-events-none absolute left-2.5 top-1/2 -translate-y-1/2"
						style="color: var(--text-muted);"
					/>
					<input
						type="search"
						placeholder="Filter tables..."
						aria-label="Filter tables"
						class="vp-input w-full py-1.5 pl-8 text-xs"
						bind:value={tableFilter}
					/>
				</div>

				{#if tablesError}
					<div
						class="rounded-lg border p-2.5 text-xs"
						style="border-color: var(--danger); color: var(--danger);"
					>
						{tablesError}
					</div>
				{:else if loadingTables}
					<div class="space-y-1.5 py-2">
						{#each [1, 2, 3] as n (n)}
							<div
								class="h-10 animate-pulse rounded-lg"
								style="background: var(--bg-surface-subtle);"
							></div>
						{/each}
					</div>
				{:else if filteredTables.length === 0}
					<div class="rounded-lg p-4 text-center text-xs" style="background: var(--bg-surface-subtle); color: var(--text-secondary);">
						<p class="font-medium">No tables found</p>
						<p class="mt-1 text-[11px]" style="color: var(--text-muted);">
							Use SQL Runner or Import .sql to create tables in <code class="font-mono">{selectedDb}</code>.
						</p>
						<div class="mt-3 flex justify-center gap-1.5">
							<button
								type="button"
								class="vp-btn vp-btn-secondary px-2 py-1 text-[11px]"
								onclick={() => (activeTab = 'sql')}
							>
								<Terminal size={12} />
								SQL
							</button>
							<button
								type="button"
								class="vp-btn vp-btn-secondary px-2 py-1 text-[11px]"
								onclick={() => (activeTab = 'import')}
							>
								<FileUp size={12} />
								Import
							</button>
						</div>
					</div>
				{:else}
					<ul class="max-h-[480px] space-y-1 overflow-y-auto pr-0.5" aria-label="Database tables">
						{#each filteredTables as tbl (tbl.name)}
							<li>
								<button
									type="button"
									class="w-full rounded-lg border px-2.5 py-2 text-left transition-colors"
									style={selectedTable === tbl.name
										? 'background: color-mix(in oklab, var(--accent) 12%, transparent); border-color: var(--accent);'
										: 'background: transparent; border-color: transparent;'}
									onclick={() => selectTable(tbl.name)}
								>
									<div class="flex items-center justify-between gap-2">
										<span class="truncate font-mono text-xs font-semibold">{tbl.name}</span>
										<span class="shrink-0 font-mono text-[10px]" style="color: var(--text-muted);">
											{tbl.sizeKb} KB
										</span>
									</div>
									<div class="mt-0.5 flex items-center justify-between text-[11px]" style="color: var(--text-secondary);">
										<span>{tbl.engine || 'table'}</span>
										<span class="font-mono">~{tbl.rowsEstimate.toLocaleString()} rows</span>
									</div>
								</button>
							</li>
						{/each}
					</ul>
				{/if}
			</aside>

			<!-- Right Main Workspace -->
			<section class="min-w-0 space-y-3">
				<!-- Sub-tabs -->
				<div
					role="tablist"
					aria-label="Database workspace views"
					class="flex flex-wrap items-center gap-1.5 rounded-xl border p-1.5"
					style="background: var(--bg-surface); border-color: var(--border-subtle);"
				>
					<button
						type="button"
						role="tab"
						aria-selected={activeTab === 'rows'}
						class="vp-btn px-3 py-1.5 text-xs"
						class:vp-btn-primary={activeTab === 'rows'}
						class:vp-btn-ghost={activeTab !== 'rows'}
						onclick={() => (activeTab = 'rows')}
					>
						<Table2 size={13} />
						Browse Rows
					</button>
					<button
						type="button"
						role="tab"
						aria-selected={activeTab === 'schema'}
						class="vp-btn px-3 py-1.5 text-xs"
						class:vp-btn-primary={activeTab === 'schema'}
						class:vp-btn-ghost={activeTab !== 'schema'}
						onclick={() => (activeTab = 'schema')}
					>
						<Columns3 size={13} />
						Schema &amp; Indexes
					</button>
					<button
						type="button"
						role="tab"
						aria-selected={activeTab === 'sql'}
						class="vp-btn px-3 py-1.5 text-xs"
						class:vp-btn-primary={activeTab === 'sql'}
						class:vp-btn-ghost={activeTab !== 'sql'}
						onclick={() => (activeTab = 'sql')}
					>
						<Terminal size={13} />
						SQL Runner
					</button>
					<button
						type="button"
						role="tab"
						aria-selected={activeTab === 'import'}
						class="vp-btn px-3 py-1.5 text-xs"
						class:vp-btn-primary={activeTab === 'import'}
						class:vp-btn-ghost={activeTab !== 'import'}
						onclick={() => (activeTab = 'import')}
					>
						<FileUp size={13} />
						Import .sql
					</button>
				</div>

				<!-- TAB 1: BROWSE ROWS -->
				{#if activeTab === 'rows'}
					<div class="vp-card p-4 space-y-3">
						{#if !selectedTable}
							<div class="py-10 text-center text-xs" style="color: var(--text-secondary);">
								Select a table from the left panel to browse its rows, or open the SQL Runner / Import .sql tab.
							</div>
						{:else}
							<div class="flex flex-wrap items-center justify-between gap-3">
								<div class="flex flex-wrap items-center gap-2">
									<span class="font-mono text-xs font-semibold">{selectedDb}.{selectedTable}</span>
									<Badge tone="neutral">{totalRows.toLocaleString()} rows</Badge>
								</div>
								<div class="flex flex-wrap items-center gap-2">
									<button
										type="button"
										class="vp-btn vp-btn-ghost px-2 py-1 text-xs"
										onclick={openTableInSqlRunner}
									>
										<Terminal size={12} />
										Query in SQL Runner
									</button>
									<label class="flex items-center gap-1.5 text-xs" style="color: var(--text-secondary);">
										<span>Per page</span>
										<select
											class="vp-input py-1 font-mono text-xs"
											value={String(rowLimit)}
											onchange={(e) => handleLimitChange(Number((e.currentTarget as HTMLSelectElement).value))}
										>
											<option value="25">25</option>
											<option value="50">50</option>
											<option value="100">100</option>
										</select>
									</label>
									<div class="flex items-center gap-1">
										<button
											type="button"
											class="vp-btn vp-btn-secondary px-2 py-1 text-xs"
											disabled={!hasPrevPage || loadingRows}
											aria-label="Previous page"
											onclick={() => handlePageChange(rowOffset - rowLimit)}
										>
											<ChevronLeft size={13} />
										</button>
										<span class="px-1.5 font-mono text-xs" style="color: var(--text-secondary);">
											{currentPage} / {totalPages}
										</span>
										<button
											type="button"
											class="vp-btn vp-btn-secondary px-2 py-1 text-xs"
											disabled={!hasNextPage || loadingRows}
											aria-label="Next page"
											onclick={() => handlePageChange(rowOffset + rowLimit)}
										>
											<ChevronRight size={13} />
										</button>
									</div>
								</div>
							</div>

							{#if rowsError}
								<div
									class="flex items-start gap-2 rounded-lg border p-3 text-xs"
									style="border-color: var(--danger); color: var(--danger);"
								>
									<AlertTriangle size={14} class="mt-0.5 shrink-0" />
									<span>{rowsError}</span>
								</div>
							{:else if loadingRows}
								<div class="space-y-2 py-4">
									{#each [1, 2, 3, 4] as n (n)}
										<div
											class="h-8 animate-pulse rounded"
											style="background: var(--bg-surface-subtle);"
										></div>
									{/each}
								</div>
							{:else if rows.length === 0}
								<div
									class="rounded-xl border p-8 text-center text-xs"
									style="background: var(--bg-surface-subtle); border-color: var(--border-subtle); color: var(--text-secondary);"
								>
									Table <code class="font-mono font-semibold">{selectedTable}</code> currently has 0 rows.
								</div>
							{:else}
								<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
								<div
									tabindex="0"
									role="region"
									aria-label={`Rows in ${selectedTable}`}
									class="vp-table-wrapper max-h-[500px] overflow-auto"
								>
									<table class="vp-table">
										<thead class="sticky top-0 z-10">
											<tr>
												{#each rowColumns as col (col)}
													<th scope="col" class="whitespace-nowrap font-mono text-[11px]">{col}</th>
												{/each}
											</tr>
										</thead>
										<tbody>
											{#each rows as row, rIdx (rIdx)}
												<tr>
													{#each row as cell, cIdx (cIdx)}
														{#if cIdx === 0}
															<th scope="row" class="max-w-[240px] truncate font-mono text-xs">
																<button
																	type="button"
																	class="max-w-full truncate text-left hover:underline"
																	title={cell}
																	onclick={() => copyCell(cell)}
																>
																	{cell}
																</button>
															</th>
														{:else}
															<td class="max-w-[260px] truncate font-mono text-xs">
																<button
																	type="button"
																	class="max-w-full truncate text-left hover:underline"
																	title={cell}
																	onclick={() => copyCell(cell)}
																>
																	{cell}
																</button>
															</td>
														{/if}
													{/each}
												</tr>
											{/each}
										</tbody>
									</table>
								</div>
								<p class="text-[11px]" style="color: var(--text-muted);">
									Click any cell value to copy its full contents to clipboard.
								</p>
							{/if}
						{/if}
					</div>
				{/if}

				<!-- TAB 2: SCHEMA & INDEXES -->
				{#if activeTab === 'schema'}
					<div class="space-y-4">
						{#if !selectedTable}
							<div class="vp-card p-10 text-center text-xs" style="color: var(--text-secondary);">
								Select a table from the left panel to inspect its columns and indexes.
							</div>
						{:else if schemaError}
							<div
								class="vp-card flex items-start gap-2 border p-4 text-xs"
								style="border-color: var(--danger); color: var(--danger);"
							>
								<AlertTriangle size={14} class="mt-0.5 shrink-0" />
								<span>{schemaError}</span>
							</div>
						{:else if loadingSchema}
							<div class="vp-card space-y-2 p-4">
								{#each [1, 2, 3] as n (n)}
									<div
										class="h-8 animate-pulse rounded"
										style="background: var(--bg-surface-subtle);"
									></div>
								{/each}
							</div>
						{:else}
							<div class="vp-card p-4 space-y-3">
								<div class="flex items-center justify-between">
									<h4 class="text-xs font-semibold uppercase tracking-wider" style="color: var(--text-muted);">
										Columns — {selectedTable} ({schemaColumns.length})
									</h4>
								</div>
								<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
								<div tabindex="0" role="region" aria-label="Table columns" class="vp-table-wrapper">
									<table class="vp-table">
										<thead>
											<tr>
												<th scope="col">Column</th>
												<th scope="col">Data Type</th>
												<th scope="col">Nullable</th>
												<th scope="col">Key</th>
												<th scope="col">Default</th>
												<th scope="col">Extra</th>
											</tr>
										</thead>
										<tbody>
											{#each schemaColumns as col (col.name)}
												<tr>
													<th scope="row" class="font-mono text-xs font-semibold">{col.name}</th>
													<td class="font-mono text-xs">{col.dataType}</td>
													<td>
														<Badge tone={col.nullable ? 'neutral' : 'ok'}>
															{col.nullable ? 'NULL' : 'NOT NULL'}
														</Badge>
													</td>
													<td>
														{#if col.key}
															<Badge tone={col.key === 'PRI' ? 'accent' : 'warn'}>{col.key}</Badge>
														{:else}
															<span style="color: var(--text-muted);">—</span>
														{/if}
													</td>
													<td class="font-mono text-xs" style="color: var(--text-secondary);">
														{col.defaultVal || '—'}
													</td>
													<td class="font-mono text-xs" style="color: var(--text-muted);">
														{col.extra || '—'}
													</td>
												</tr>
											{/each}
										</tbody>
									</table>
								</div>
							</div>

							<div class="vp-card p-4 space-y-3">
								<h4 class="text-xs font-semibold uppercase tracking-wider" style="color: var(--text-muted);">
									Indexes ({schemaIndexes.length})
								</h4>
								{#if schemaIndexes.length === 0}
									<p class="text-xs" style="color: var(--text-secondary);">No indexes reported for this table.</p>
								{:else}
									<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
									<div tabindex="0" role="region" aria-label="Table indexes" class="vp-table-wrapper">
										<table class="vp-table">
											<thead>
												<tr>
													<th scope="col">Index Name</th>
													<th scope="col">Column / Definition</th>
													<th scope="col">Uniqueness</th>
													<th scope="col">Type</th>
												</tr>
											</thead>
											<tbody>
												{#each schemaIndexes as idx, idxPos (`${idx.name}-${idxPos}`)}
													<tr>
														<th scope="row" class="font-mono text-xs font-semibold">{idx.name}</th>
														<td class="font-mono text-xs" style="color: var(--text-secondary);">{idx.column}</td>
														<td>
															<Badge tone={idx.unique ? 'accent' : 'neutral'}>
																{idx.unique ? 'UNIQUE' : 'INDEX'}
															</Badge>
														</td>
														<td class="font-mono text-xs">{idx.indexType}</td>
													</tr>
												{/each}
											</tbody>
										</table>
									</div>
								{/if}
							</div>
						{/if}
					</div>
				{/if}

				<!-- TAB 3: SQL RUNNER -->
				{#if activeTab === 'sql'}
					<div class="vp-card p-4 space-y-4">
						<div class="flex flex-wrap items-center justify-between gap-2">
							<div>
								<h4 class="text-xs font-semibold">SQL Runner — <code class="font-mono">{selectedDb}</code></h4>
								<p class="text-[11px]" style="color: var(--text-muted);">
									Press <kbd class="rounded border px-1 py-0.5 font-mono text-[10px]">Ctrl+Enter</kbd> to execute. Result grid displays up to 500 rows.
								</p>
							</div>
							<div class="flex flex-wrap items-center gap-1.5">
								<button
									type="button"
									class="vp-btn vp-btn-ghost px-2 py-1 text-[11px]"
									onclick={() => applyQuickSnippet('tables')}
								>
									List Tables
								</button>
								{#if selectedTable}
									<button
										type="button"
										class="vp-btn vp-btn-ghost px-2 py-1 text-[11px]"
										onclick={() => applyQuickSnippet('select')}
									>
										SELECT *
									</button>
									<button
										type="button"
										class="vp-btn vp-btn-ghost px-2 py-1 text-[11px]"
										onclick={() => applyQuickSnippet('count')}
									>
										COUNT(*)
									</button>
								{/if}
							</div>
						</div>

						<textarea
							rows="6"
							spellcheck="false"
							aria-label="SQL query editor"
							placeholder={pluginId === 'mariadb-db'
								? 'SELECT * FROM users LIMIT 25;'
								: "SELECT tablename FROM pg_tables WHERE schemaname = 'public';"}
							class="vp-input w-full font-mono text-xs leading-relaxed"
							bind:value={sqlInput}
							onkeydown={handleSqlKeydown}
						></textarea>

						<div class="flex flex-wrap items-center justify-between gap-2">
							<div class="flex items-center gap-2 text-xs" style="color: var(--text-secondary);">
								{#if sqlResult}
									<Clock size={13} />
									<span>{sqlResult.message}</span>
								{/if}
							</div>
							<button
								type="button"
								class="vp-btn vp-btn-primary text-xs"
								disabled={runningSql || !sqlInput.trim()}
								onclick={executeSql}
							>
								<Play size={13} />
								{runningSql ? 'Running...' : 'Run Query'}
							</button>
						</div>

						{#if sqlError}
							<div
								class="flex items-start gap-2 rounded-xl border p-3 font-mono text-xs"
								style="border-color: var(--danger); color: var(--danger); background: color-mix(in oklab, var(--danger) 8%, transparent);"
							>
								<AlertTriangle size={14} class="mt-0.5 shrink-0" />
								<pre class="whitespace-pre-wrap break-all">{sqlError}</pre>
							</div>
						{/if}

						{#if sqlResult}
							{#if sqlResult.columns.length > 0}
								<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
								<div
									tabindex="0"
									role="region"
									aria-label="SQL query results"
									class="vp-table-wrapper max-h-[420px] overflow-auto"
								>
									<table class="vp-table">
										<thead class="sticky top-0 z-10">
											<tr>
												{#each sqlResult.columns as col, cIdx (`${col}-${cIdx}`)}
													<th scope="col" class="whitespace-nowrap font-mono text-[11px]">{col}</th>
												{/each}
											</tr>
										</thead>
										<tbody>
											{#each sqlResult.rows as row, rIdx (rIdx)}
												<tr>
													{#each row as cell, cIdx (cIdx)}
														{#if cIdx === 0}
															<th scope="row" class="max-w-[260px] truncate font-mono text-xs">
																<button
																	type="button"
																	class="max-w-full truncate text-left hover:underline"
																	title={cell}
																	onclick={() => copyCell(cell)}
																>
																	{cell}
																</button>
															</th>
														{:else}
															<td class="max-w-[280px] truncate font-mono text-xs">
																<button
																	type="button"
																	class="max-w-full truncate text-left hover:underline"
																	title={cell}
																	onclick={() => copyCell(cell)}
																>
																	{cell}
																</button>
															</td>
														{/if}
													{/each}
												</tr>
											{/each}
										</tbody>
									</table>
								</div>
							{:else}
								<div
									class="flex items-center gap-2 rounded-xl border p-3 text-xs"
									style="border-color: var(--ok); color: var(--ok); background: color-mix(in oklab, var(--ok) 8%, transparent);"
								>
									<ShieldCheck size={14} />
									<span>{sqlResult.message}</span>
								</div>
							{/if}
						{/if}
					</div>
				{/if}

				<!-- TAB 4: IMPORT .SQL -->
				{#if activeTab === 'import'}
					<div class="vp-card p-4 space-y-4">
						<div
							class="flex items-start gap-2.5 rounded-xl border p-3 text-xs"
							style="background: var(--bg-surface-subtle); border-color: var(--border-subtle);"
						>
							<ShieldCheck size={15} class="mt-0.5 shrink-0" style="color: var(--ok);" />
							<div>
								<p class="font-semibold">Direct .sql File Import (up to 10 MiB)</p>
								<p class="mt-0.5" style="color: var(--text-secondary);">
									Streams SQL straight into <code class="font-mono">{selectedDb}</code> over the isolated sidecar Unix socket. Self-Protection Guard blocks imports into system/template databases.
								</p>
							</div>
						</div>

						<div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
							<label class="block space-y-1.5 text-xs font-medium">
								<span>Choose .sql File</span>
								<input
									type="file"
									accept=".sql,.txt"
									class="vp-input w-full text-xs"
									onchange={handleSqlFileSelect}
								/>
							</label>
							<label class="block space-y-1.5 text-xs font-medium">
								<span>Filename Label</span>
								<input
									type="text"
									class="vp-input w-full font-mono text-xs"
									bind:value={importFilename}
								/>
							</label>
						</div>

						<label class="block space-y-1.5 text-xs font-medium">
							<span>SQL Script Preview / Paste</span>
							<textarea
								rows="8"
								spellcheck="false"
								placeholder="-- Paste SQL dump or pick a .sql file above&#10;CREATE TABLE IF NOT EXISTS items (id INT PRIMARY KEY, name VARCHAR(120));"
								class="vp-input w-full font-mono text-xs leading-relaxed"
								bind:value={importSqlText}
							></textarea>
						</label>

						{#if importError}
							<div
								class="flex items-start gap-2 rounded-xl border p-3 font-mono text-xs"
								style="border-color: var(--danger); color: var(--danger);"
							>
								<AlertTriangle size={14} class="mt-0.5 shrink-0" />
								<pre class="whitespace-pre-wrap break-all">{importError}</pre>
							</div>
						{/if}

						{#if importResultMsg}
							<div
								class="flex items-center gap-2 rounded-xl border p-3 text-xs"
								style="border-color: var(--ok); color: var(--ok);"
							>
								<ShieldCheck size={14} />
								<span>{importResultMsg}</span>
							</div>
						{/if}

						<div class="flex items-center justify-between gap-2">
							<span class="font-mono text-[11px]" style="color: var(--text-muted);">
								Payload: {(importSqlText.length / 1024).toFixed(1)} KB
							</span>
							<button
								type="button"
								class="vp-btn vp-btn-primary text-xs"
								disabled={importing || !importSqlText.trim() || !selectedDb}
								onclick={handleRunImport}
							>
								<FileUp size={13} />
								{importing ? 'Importing...' : `Import into ${selectedDb}`}
							</button>
						</div>
					</div>
				{/if}
			</section>
		</div>
	{/if}
</div>
