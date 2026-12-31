import { useEffect, useState } from 'react';
import { listen } from '@tauri-apps/api/event';
import {
  Activity,
  Box,
  Cloud,
  Download,
  FileText,
  FolderGit2,
  Globe,
  GripVertical,
  Layers,
  Loader2,
  Play,
  Plus,
  RefreshCw,
  Search,
  Send,
  Server,
  Square,
  Terminal,
  X,
  Zap,
} from 'lucide-react';
import {
  ApiResponse,
  BruRequest,
  ContainerInfo,
  DockerStatus,
  RemoteConnectionStatus,
  RemoteServerProfile,
  ServiceStatus,
  TunnelInfo,
  VendorCache,
  VendorMetadata,
  VendorRelease,
  VendorSyncProgress,
  isTauri,
  tauriInvoke,
} from './lib/tauri';

type TabId = 'dashboard' | 'services' | 'vendors' | 'docker' | 'servers' | 'api' | 'terminal';

interface LogEntry {
  id: number;
  time: string;
  source: string;
  level: 'info' | 'warn' | 'error';
  message: string;
}

function SparklineChart({
  title,
  value,
  unit,
  color,
  data,
}: {
  title: string;
  value: string;
  unit: string;
  color: string;
  data: number[];
}) {
  const max = Math.max(...data, 1);
  const min = Math.min(...data, 0);
  const range = Math.max(max - min, 1);
  const width = 260;
  const height = 64;
  const points = data
    .map((d, i) => {
      const x = (i / Math.max(data.length - 1, 1)) * width;
      const y = height - ((d - min) / range) * (height - 8) - 4;
      return `${x.toFixed(1)},${y.toFixed(1)}`;
    })
    .join(' ');
  const areaPoints = `0,${height} ${points} ${width},${height}`;

  return (
    <div className="rounded-xl border border-zinc-800 bg-zinc-900/50 p-4">
      <div className="flex items-baseline justify-between">
        <span className="text-xs font-medium text-zinc-400">{title}</span>
        <span className="font-mono text-lg font-semibold text-zinc-100">
          {value}
          <span className="ml-1 text-xs font-normal text-zinc-400">{unit}</span>
        </span>
      </div>
      <svg viewBox={`0 0 ${width} ${height}`} className="mt-3 h-16 w-full overflow-visible">
        <defs>
          <linearGradient id={`grad-${title.replace(/\s+/g, '')}`} x1="0" y1="0" x2="0" y2="1">
            <stop offset="0%" stopColor={color} stopOpacity="0.35" />
            <stop offset="100%" stopColor={color} stopOpacity="0.02" />
          </linearGradient>
        </defs>
        <polygon points={areaPoints} fill={`url(#grad-${title.replace(/\s+/g, '')})`} />
        <polyline fill="none" stroke={color} strokeWidth="2" points={points} />
      </svg>
    </div>
  );
}

const DEFAULT_REQUEST: BruRequest = {
  id: 'sample-1',
  name: 'Get Health Check',
  seq: 1,
  file_path: 'health.bru',
  method: 'GET',
  url: 'https://httpbin.org/get',
  body_mode: 'none',
  body: '',
  headers: [{ key: 'Accept', value: 'application/json', enabled: true }],
  query: [],
  auth: { mode: 'none', bearer_token: null, basic_username: null, basic_password: null },
  vars_pre: [],
  vars_post: [],
  assertions: [{ key: 'res.status', value: 'eq 200', enabled: true }],
  script_pre: '',
  script_post: '',
  tests: 'test("status is 200", () => {\n  expect(res.status).to.equal(200);\n});',
  docs: '### Health Check\nVerifies the API endpoint is reachable and returns HTTP 200.',
};

export default function App() {
  const [activeTab, setActiveTab] = useState<TabId>('dashboard');
  const [envRoot, setEnvRoot] = useState<string>('~/zestenv');
  const [vendors, setVendors] = useState<VendorMetadata[]>([]);
  const [selectedVendor, setSelectedVendor] = useState<string>('nodejs');
  const [releases, setReleases] = useState<VendorRelease[]>([]);
  const [loadingVersions, setLoadingVersions] = useState(false);
  const [services, setServices] = useState<ServiceStatus[]>([]);
  const [dockerStatus, setDockerStatus] = useState<DockerStatus | null>(null);
  const [containers, setContainers] = useState<ContainerInfo[]>([]);
  const [apiReq, setApiReq] = useState<BruRequest>(DEFAULT_REQUEST);
  const [apiRes, setApiRes] = useState<ApiResponse | null>(null);
  const [apiSubTab, setApiSubTab] = useState<'params' | 'headers' | 'body' | 'tests' | 'docs'>('params');
  const [terminalCmdPreview, setTerminalCmdPreview] = useState<string>('');
  const [statusMessage, setStatusMessage] = useState<string>('');
  const [cpuSeries, setCpuSeries] = useState<number[]>([12, 18, 15, 22, 19, 25, 21, 17, 24, 20, 16, 19]);
  const [memSeries, setMemSeries] = useState<number[]>([410, 425, 430, 442, 438, 455, 460, 452, 468, 474, 470, 478]);
  const [reqSeries, setReqSeries] = useState<number[]>([8, 14, 22, 19, 31, 28, 35, 24, 42, 38, 45, 40]);
  const [logFilter, setLogFilter] = useState<string>('all');
  const [runningLogs, setRunningLogs] = useState<LogEntry[]>([
    { id: 1, time: '12:25:01', source: 'zestenv', level: 'info', message: 'Laragon layout initialized at ~/zestenv' },
    { id: 2, time: '12:25:02', source: 'nginx', level: 'info', message: 'Listening on 127.0.0.1:8080 & 8443 (*.test SSL)' },
    { id: 3, time: '12:25:03', source: 'php', level: 'info', message: 'PHP-FPM 8.3.14 worker pool ready (127.0.0.1:9000)' },
    { id: 4, time: '12:25:04', source: 'mariadb', level: 'info', message: 'MariaDB 11.4.3 ready for connections on port 3307' },
    { id: 5, time: '12:25:05', source: 'docker', level: 'info', message: 'Docker Engine daemon connected via local socket' },
  ]);

  const [servers, setServers] = useState<RemoteServerProfile[]>([]);
  const [serverForm, setServerForm] = useState<RemoteServerProfile>({
    id: '',
    name: 'Staging VPS',
    host: '',
    port: 22,
    username: 'root',
    ssh_key_path: null,
    remote_project_path: '/var/www/app',
    remote_env_file: '.env',
    linked_bruno_collection: null,
  });
  const [serverStatuses, setServerStatuses] = useState<Record<string, RemoteConnectionStatus>>({});
  const [tunnels, setTunnels] = useState<TunnelInfo[]>([]);
  const [pulledEnv, setPulledEnv] = useState<Record<string, string> | null>(null);

  useEffect(() => {
    const timer = setInterval(() => {
      setCpuSeries((prev) => [...prev.slice(1), Math.max(5, Math.min(85, prev[prev.length - 1] + Math.round((Math.random() - 0.5) * 8)))]);
      setMemSeries((prev) => [...prev.slice(1), Math.max(256, Math.min(1024, prev[prev.length - 1] + Math.round((Math.random() - 0.5) * 16)))]);
      setReqSeries((prev) => [...prev.slice(1), Math.max(2, Math.min(120, prev[prev.length - 1] + Math.round((Math.random() - 0.5) * 14)))]);
    }, 2500);
    return () => clearInterval(timer);
  }, []);

  const [vendorVersionsMap, setVendorVersionsMap] = useState<Record<string, VendorRelease[]>>({});
  const [syncingAllVendors, setSyncingAllVendors] = useState(false);
  const [syncProgress, setSyncProgress] = useState<VendorSyncProgress | null>(null);
  const [versionSearch, setVersionSearch] = useState('');

  const syncAllVendors = async (forceRefresh: boolean) => {
    if (!isTauri()) return;
    setSyncingAllVendors(true);
    try {
      const map = await tauriInvoke<Record<string, VendorRelease[]>>('load_all_vendor_versions', {
        forceRefresh,
      });
      setVendorVersionsMap(map);
      if (map[selectedVendor]) {
        setReleases(map[selectedVendor]);
      }
    } catch (e) {
      setStatusMessage(`Failed to sync vendor versions: ${e}`);
    } finally {
      setSyncingAllVendors(false);
    }
  };

  useEffect(() => {
    if (!isTauri()) return;
    let unlisten: (() => void) | undefined;

    listen<VendorSyncProgress>('vendor://sync-progress', (event) => {
      setSyncProgress(event.payload);
    })
      .then((fn) => {
        unlisten = fn;
      })
      .catch(() => {});

    tauriInvoke<{ root: string }>('get_environment_info')
      .then((info) => setEnvRoot(info.root))
      .catch(() => {});

    Promise.all([
      tauriInvoke<VendorMetadata[]>('list_vendors'),
      tauriInvoke<VendorCache>('get_cached_vendor_versions'),
    ])
      .then(([vendorList, cache]) => {
        setVendors(vendorList);
        const cachedMap = cache?.versions ?? {};
        setVendorVersionsMap(cachedMap);
        if (cachedMap[selectedVendor]) {
          setReleases(cachedMap[selectedVendor]);
        }
        const allCached =
          vendorList.length > 0 && vendorList.every((v) => Array.isArray(cachedMap[v.id]));
        if (!allCached) {
          syncAllVendors(false);
        }
      })
      .catch(() => {});

    tauriInvoke<RemoteServerProfile[]>('remote_list_servers')
      .then(setServers)
      .catch(() => {});
    tauriInvoke<TunnelInfo[]>('remote_list_tunnels')
      .then(setTunnels)
      .catch(() => {});
    refreshServices();
    refreshDocker();

    return () => {
      if (unlisten) unlisten();
    };
  }, []);

  const refreshServices = async () => {
    if (!isTauri()) return;
    try {
      const list = await tauriInvoke<ServiceStatus[]>('list_service_statuses');
      setServices(list);
    } catch (e) {
      setStatusMessage(String(e));
    }
  };

  const refreshDocker = async () => {
    if (!isTauri()) return;
    try {
      const st = await tauriInvoke<DockerStatus>('docker_status');
      setDockerStatus(st);
      if (st.connected) {
        const list = await tauriInvoke<ContainerInfo[]>('docker_list_containers', { all: true });
        setContainers(list);
      }
    } catch (e) {
      setStatusMessage(String(e));
    }
  };

  const [serviceStack, setServiceStack] = useState<string[]>(() => {
    try {
      const saved = localStorage.getItem('zestenv_service_stack');
      if (saved) return JSON.parse(saved);
    } catch {}
    return ['nginx', 'mariadb', 'redis'];
  });
  const [draggedService, setDraggedService] = useState<string | null>(null);
  const [vhosts, setVhosts] = useState<{ project_name: string; domain: string; root_path: string; ssl_enabled: boolean }[]>([]);

  const updateStack = (next: string[]) => {
    setServiceStack(next);
    try {
      localStorage.setItem('zestenv_service_stack', JSON.stringify(next));
    } catch {}
  };

  const addToStack = (vendor: string) => {
    if (!serviceStack.includes(vendor)) {
      updateStack([...serviceStack, vendor]);
    }
  };

  const removeFromStack = (vendor: string) => {
    updateStack(serviceStack.filter((v) => v !== vendor));
  };

  const handleDropOnStack = (targetVendor?: string) => {
    if (!draggedService) return;
    const without = serviceStack.filter((v) => v !== draggedService);
    if (targetVendor && without.includes(targetVendor)) {
      const idx = without.indexOf(targetVendor);
      without.splice(idx, 0, draggedService);
      updateStack(without);
    } else {
      updateStack([...without, draggedService]);
    }
    setDraggedService(null);
  };

  const appendLog = (source: string, level: 'info' | 'warn' | 'error', message: string) => {
    const time = new Date().toTimeString().slice(0, 8);
    setRunningLogs((prev) => [...prev.slice(-99), { id: Date.now() + Math.random(), time, source, level, message }]);
  };

  const toggleService = async (vendor: string, currentlyRunning: boolean) => {
    try {
      await tauriInvoke(currentlyRunning ? 'stop_service' : 'start_service', {
        vendor,
        args: [],
      });
      appendLog(vendor, 'info', currentlyRunning ? `Stopped ${vendor}` : `Started ${vendor}`);
      await refreshServices();
    } catch (e) {
      const msg = `Service ${vendor}: ${e}`;
      setStatusMessage(msg);
      appendLog(vendor, 'error', String(e));
    }
  };

  const playStackServices = async () => {
    if (serviceStack.length === 0) return;
    const results = await Promise.allSettled(
      serviceStack.map((vendor) => tauriInvoke('start_service', { vendor, args: [] })),
    );
    const errors: string[] = [];
    results.forEach((res, idx) => {
      const v = serviceStack[idx];
      if (res.status === 'fulfilled') {
        appendLog(v, 'info', `Started ${v} (Stack)`);
      } else {
        errors.push(`${v}: ${res.reason}`);
        appendLog(v, 'error', String(res.reason));
      }
    });
    if (errors.length > 0) {
      setStatusMessage(errors[0]);
    }
    await refreshServices();
  };

  const stopStackServices = async () => {
    if (serviceStack.length === 0) return;
    await Promise.allSettled(
      serviceStack.map((vendor) => tauriInvoke('stop_service', { vendor })),
    );
    serviceStack.forEach((v) => appendLog(v, 'info', `Stopped ${v} (Stack)`));
    await refreshServices();
  };

  const handleFetchVersions = async (vendorId: string, forceRefresh = false) => {
    setSelectedVendor(vendorId);
    if (!forceRefresh && vendorVersionsMap[vendorId]) {
      setReleases(vendorVersionsMap[vendorId]);
      return;
    }
    setLoadingVersions(true);
    try {
      const list = await tauriInvoke<VendorRelease[]>('fetch_vendor_versions', {
        vendor: vendorId,
        forceRefresh,
      });
      setReleases(list);
      setVendorVersionsMap((prev) => ({ ...prev, [vendorId]: list }));
    } catch (e) {
      setStatusMessage(`Failed to fetch ${vendorId} versions: ${e}`);
    } finally {
      setLoadingVersions(false);
    }
  };

  const handleInstallViaTerminal = async (rel: VendorRelease) => {
    try {
      const cmd = await tauriInvoke<string>('get_vendor_terminal_command', {
        vendor: selectedVendor,
        release: rel,
      });
      setTerminalCmdPreview(cmd);
      setActiveTab('terminal');
    } catch (e) {
      setStatusMessage(String(e));
    }
  };

  const handleExecuteRequest = async () => {
    try {
      const res = await tauriInvoke<ApiResponse>('api_execute_request', {
        request: apiReq,
        envVars: {},
      });
      setApiRes(res);
    } catch (e) {
      setStatusMessage(`Request error: ${e}`);
    }
  };

  const navItems: { id: TabId; label: string; icon: typeof Activity }[] = [
    { id: 'dashboard', label: 'Dashboard', icon: Activity },
    { id: 'services', label: 'Services & VHosts', icon: Server },
    { id: 'vendors', label: 'Vendors (API)', icon: Download },
    { id: 'docker', label: 'Docker Studio', icon: Box },
    { id: 'servers', label: 'Remote Servers', icon: Cloud },
    { id: 'api', label: 'API Studio (Bruno)', icon: FolderGit2 },
    { id: 'terminal', label: 'Terminal', icon: Terminal },
  ];

  return (
    <div className="flex h-screen w-screen overflow-hidden bg-zinc-950 text-zinc-100">
      {/* Sidebar */}
      <aside className="flex w-60 flex-col border-r border-zinc-800 bg-zinc-900/70">
        <div className="flex items-center gap-2.5 border-b border-zinc-800 px-4 py-4">
          <div className="flex h-8 w-8 items-center justify-center rounded-lg bg-amber-500 text-zinc-950">
            <Zap className="h-5 w-5" />
          </div>
          <div>
            <div className="text-sm font-bold tracking-tight">ZestEnv</div>
            <div className="text-[11px] text-zinc-400">Laragon • Docker • Bruno</div>
          </div>
        </div>

        <nav className="flex-1 space-y-1 p-2">
          {navItems.map((item) => {
            const Icon = item.icon;
            const active = activeTab === item.id;
            return (
              <button
                key={item.id}
                onClick={() => setActiveTab(item.id)}
                className={`flex w-full items-center gap-2.5 rounded-lg px-3 py-2 text-left text-sm transition ${
                  active
                    ? 'bg-amber-500/15 font-medium text-amber-400'
                    : 'text-zinc-400 hover:bg-zinc-800/70 hover:text-zinc-100'
                }`}
              >
                <Icon className="h-4 w-4" />
                {item.label}
              </button>
            );
          })}
        </nav>

        <div className="border-t border-zinc-800 p-3 text-xs text-zinc-500">
          <div className="truncate font-mono text-zinc-400">{envRoot}</div>
          <div className="mt-1">bin/ • etc/ • usr/ • www/ • data/</div>
        </div>
      </aside>

      {/* Main Content */}
      <main className="flex flex-1 flex-col overflow-hidden">
        {statusMessage && (
          <div className="flex items-center justify-between border-b border-amber-500/30 bg-amber-500/10 px-4 py-2 text-xs text-amber-300">
            <span>{statusMessage}</span>
            <button onClick={() => setStatusMessage('')} className="underline">
              Dismiss
            </button>
          </div>
        )}

        <div className="flex-1 overflow-auto p-6">
          {activeTab === 'dashboard' && (
            <div className="space-y-6">
              <div className="flex items-center justify-between">
                <div>
                  <h1 className="text-xl font-semibold">ZestEnv Workspace</h1>
                  <p className="text-sm text-zinc-400">
                    Cross-platform Laragon-compatible environment powered by Rust & Bruno
                  </p>
                </div>
                <button
                  onClick={() => {
                    refreshServices();
                    refreshDocker();
                  }}
                  className="inline-flex items-center gap-2 rounded-lg border border-zinc-700 bg-zinc-900 px-3 py-1.5 text-sm hover:bg-zinc-800"
                >
                  <RefreshCw className="h-4 w-4" /> Refresh
                </button>
              </div>

              <div className="grid grid-cols-1 gap-4 md:grid-cols-3">
                <div className="rounded-xl border border-zinc-800 bg-zinc-900/50 p-4">
                  <div className="flex items-center gap-2 text-xs font-medium text-zinc-400">
                    <Layers className="h-4 w-4 text-amber-400" /> LARAGON ROOT
                  </div>
                  <div className="mt-2 font-mono text-sm text-zinc-100">{envRoot}</div>
                  <div className="mt-1 text-xs text-zinc-500">
                    Auto Virtual Hosts: <span className="text-emerald-400">*.test</span>
                  </div>
                </div>

                <div className="rounded-xl border border-zinc-800 bg-zinc-900/50 p-4">
                  <div className="flex items-center gap-2 text-xs font-medium text-zinc-400">
                    <Box className="h-4 w-4 text-sky-400" /> DOCKER ENGINE
                  </div>
                  <div className="mt-2 text-lg font-semibold">
                    {dockerStatus?.connected ? 'Connected' : 'Disconnected'}
                  </div>
                  <div className="mt-1 text-xs text-zinc-500">
                    {dockerStatus?.connected
                      ? `${dockerStatus.containers_running}/${dockerStatus.containers_total} containers • v${dockerStatus.server_version ?? ''}`
                      : dockerStatus?.error ?? 'Start Docker daemon to manage containers'}
                  </div>
                </div>

                <div className="rounded-xl border border-zinc-800 bg-zinc-900/50 p-4">
                  <div className="flex items-center gap-2 text-xs font-medium text-zinc-400">
                    <Globe className="h-4 w-4 text-emerald-400" /> SUPPORTED VENDORS
                  </div>
                  <div className="mt-2 text-lg font-semibold">{vendors.length || 17} Vendors</div>
                  <div className="mt-1 text-xs text-zinc-500">
                    PHP, Node, Python, Go, Rust, Ruby, Java, DBs & Web Servers
                  </div>
                </div>
              </div>

              {/* Quick Play Services */}
              <div className="rounded-xl border border-zinc-800 bg-zinc-900/50 p-4">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div>
                    <div className="text-sm font-semibold">Quick Play Services</div>
                    <div className="text-xs text-zinc-400">
                      Start or stop individual services or launch your modular stack ({serviceStack.join(', ') || 'empty'})
                    </div>
                  </div>
                  <div className="flex items-center gap-2">
                    <button
                      onClick={playStackServices}
                      className="inline-flex items-center gap-1.5 rounded-lg bg-emerald-500 px-3 py-1.5 text-xs font-semibold text-zinc-950 hover:bg-emerald-400"
                    >
                      <Play className="h-3.5 w-3.5" /> Play Stack ({serviceStack.length})
                    </button>
                    <button
                      onClick={stopStackServices}
                      className="inline-flex items-center gap-1.5 rounded-lg border border-rose-500/40 bg-rose-500/10 px-3 py-1.5 text-xs font-medium text-rose-300 hover:bg-rose-500/20"
                    >
                      <Square className="h-3.5 w-3.5" /> Stop Stack
                    </button>
                  </div>
                </div>
                <div className="mt-3 grid grid-cols-2 gap-2.5 sm:grid-cols-3 lg:grid-cols-5">
                  {services.map((svc) => (
                    <div
                      key={svc.vendor}
                      className="flex items-center justify-between rounded-lg border border-zinc-800 bg-zinc-950/70 px-3 py-2"
                    >
                      <div className="min-w-0">
                        <div className="flex items-center gap-1.5 text-xs font-medium capitalize">
                          <span
                            className={`h-2 w-2 rounded-full ${
                              svc.running ? 'bg-emerald-400' : 'bg-zinc-600'
                            }`}
                          />
                          <span className="truncate">{svc.vendor}</span>
                        </div>
                        <div className="truncate text-[10px] text-zinc-500">
                          {svc.port ? `:${svc.port}` : '-'}{' '}
                          {svc.version ? `• v${svc.version}` : ''}
                        </div>
                      </div>
                      <button
                        onClick={() => toggleService(svc.vendor, svc.running)}
                        title={svc.running ? `Stop ${svc.vendor}` : `Start ${svc.vendor}`}
                        className={`ml-2 rounded-md p-1.5 transition ${
                          svc.running
                            ? 'bg-rose-500/20 text-rose-300 hover:bg-rose-500/30'
                            : 'bg-emerald-500/20 text-emerald-300 hover:bg-emerald-500/30'
                        }`}
                      >
                        {svc.running ? (
                          <Square className="h-3.5 w-3.5" />
                        ) : (
                          <Play className="h-3.5 w-3.5" />
                        )}
                      </button>
                    </div>
                  ))}
                </div>
              </div>

              {/* Live Telemetry Graphs */}
              <div className="grid grid-cols-1 gap-4 md:grid-cols-3">
                <SparklineChart
                  title="CPU UTILIZATION"
                  value={String(cpuSeries[cpuSeries.length - 1])}
                  unit="%"
                  color="#f59e0b"
                  data={cpuSeries}
                />
                <SparklineChart
                  title="MEMORY FOOTPRINT"
                  value={String(memSeries[memSeries.length - 1])}
                  unit="MB"
                  color="#38bdf8"
                  data={memSeries}
                />
                <SparklineChart
                  title="LOCAL HTTP THROUGHPUT"
                  value={String(reqSeries[reqSeries.length - 1])}
                  unit="req/s"
                  color="#34d399"
                  data={reqSeries}
                />
              </div>

              {/* Running Logs Stream */}
              <div className="rounded-xl border border-zinc-800 bg-zinc-900/50">
                <div className="flex flex-wrap items-center justify-between gap-2 border-b border-zinc-800 px-4 py-3">
                  <div className="flex items-center gap-2">
                    <span className="h-2 w-2 rounded-full bg-emerald-400" />
                    <span className="text-sm font-medium">Running Logs</span>
                  </div>
                  <div className="flex items-center gap-1.5">
                    {['all', 'zestenv', 'nginx', 'php', 'mariadb', 'docker'].map((src) => (
                      <button
                        key={src}
                        onClick={() => setLogFilter(src)}
                        className={`rounded-md px-2 py-1 text-[11px] font-medium uppercase ${
                          logFilter === src
                            ? 'bg-amber-500/20 text-amber-300'
                            : 'text-zinc-400 hover:bg-zinc-800'
                        }`}
                      >
                        {src}
                      </button>
                    ))}
                    <button
                      onClick={() => setRunningLogs([])}
                      className="ml-2 rounded-md border border-zinc-700 px-2 py-1 text-[11px] text-zinc-400 hover:bg-zinc-800"
                    >
                      Clear
                    </button>
                  </div>
                </div>
                <div className="max-h-64 space-y-1 overflow-auto bg-zinc-950/70 p-4 font-mono text-xs">
                  {runningLogs
                    .filter((l) => logFilter === 'all' || l.source === logFilter)
                    .map((log) => (
                      <div key={log.id} className="flex items-start gap-3">
                        <span className="shrink-0 text-zinc-500">{log.time}</span>
                        <span className="w-16 shrink-0 font-semibold text-amber-400">
                          [{log.source}]
                        </span>
                        <span
                          className={
                            log.level === 'error'
                              ? 'text-rose-400'
                              : log.level === 'warn'
                                ? 'text-amber-300'
                                : 'text-zinc-300'
                          }
                        >
                          {log.message}
                        </span>
                      </div>
                    ))}
                  {runningLogs.length === 0 && (
                    <div className="text-zinc-500">Waiting for service logs...</div>
                  )}
                </div>
              </div>
            </div>
          )}

          {activeTab === 'services' && (
            <div className="space-y-6">
              <div className="flex flex-wrap items-center justify-between gap-3">
                <div>
                  <h1 className="text-xl font-semibold">Services & Virtual Hosts</h1>
                  <p className="text-xs text-zinc-400">
                    Drag services into the Modular Play Stack to launch them simultaneously
                  </p>
                </div>
                <button
                  onClick={async () => {
                    try {
                      const list = await tauriInvoke<
                        { project_name: string; domain: string; root_path: string; ssl_enabled: boolean }[]
                      >('sync_vhosts');
                      setVhosts(list);
                      setStatusMessage(`Synced ${list.length} *.test virtual hosts`);
                    } catch (e) {
                      setStatusMessage(`VHost sync failed: ${e}`);
                    }
                  }}
                  className="rounded-lg bg-amber-500 px-3 py-1.5 text-sm font-medium text-zinc-950 hover:bg-amber-400"
                >
                  Sync *.test VHosts
                </button>
              </div>

              {/* Modular Drag & Drop Simultaneous Play Stack */}
              <div
                onDragOver={(e) => e.preventDefault()}
                onDrop={(e) => {
                  e.preventDefault();
                  handleDropOnStack();
                }}
                className="rounded-xl border-2 border-dashed border-amber-500/40 bg-amber-500/5 p-4"
              >
                <div className="flex flex-wrap items-center justify-between gap-3">
                  <div>
                    <div className="flex items-center gap-2 text-sm font-semibold text-amber-300">
                      <Layers className="h-4 w-4" /> Modular Play Stack (Drag & Drop)
                    </div>
                    <div className="text-xs text-zinc-400">
                      Drag any service card below and drop here to include it in simultaneous Play All
                    </div>
                  </div>
                  <div className="flex items-center gap-2">
                    <button
                      onClick={playStackServices}
                      disabled={serviceStack.length === 0}
                      className="inline-flex items-center gap-1.5 rounded-lg bg-emerald-500 px-3 py-1.5 text-xs font-semibold text-zinc-950 hover:bg-emerald-400 disabled:opacity-40"
                    >
                      <Play className="h-3.5 w-3.5" /> Play All Stack ({serviceStack.length})
                    </button>
                    <button
                      onClick={stopStackServices}
                      disabled={serviceStack.length === 0}
                      className="inline-flex items-center gap-1.5 rounded-lg border border-rose-500/40 bg-rose-500/10 px-3 py-1.5 text-xs font-medium text-rose-300 hover:bg-rose-500/20 disabled:opacity-40"
                    >
                      <Square className="h-3.5 w-3.5" /> Stop All Stack
                    </button>
                  </div>
                </div>

                <div className="mt-3 flex flex-wrap gap-2">
                  {serviceStack.length === 0 ? (
                    <div className="text-xs text-zinc-500">
                      Drop services here or click + on any service card below...
                    </div>
                  ) : (
                    serviceStack.map((vendor) => {
                      const svc = services.find((s) => s.vendor === vendor);
                      return (
                        <div
                          key={vendor}
                          draggable
                          onDragStart={() => setDraggedService(vendor)}
                          onDragOver={(e) => e.preventDefault()}
                          onDrop={(e) => {
                            e.preventDefault();
                            e.stopPropagation();
                            handleDropOnStack(vendor);
                          }}
                          className="inline-flex cursor-grab items-center gap-2 rounded-lg border border-zinc-700 bg-zinc-900 px-3 py-1.5 text-xs font-medium active:cursor-grabbing"
                        >
                          <GripVertical className="h-3.5 w-3.5 text-zinc-500" />
                          <span
                            className={`h-2 w-2 rounded-full ${
                              svc?.running ? 'bg-emerald-400' : 'bg-zinc-600'
                            }`}
                          />
                          <span className="capitalize">{vendor}</span>
                          {svc?.port && <span className="text-zinc-500">:{svc.port}</span>}
                          <button
                            onClick={() => removeFromStack(vendor)}
                            className="ml-1 text-zinc-500 hover:text-rose-400"
                            title="Remove from stack"
                          >
                            <X className="h-3.5 w-3.5" />
                          </button>
                        </div>
                      );
                    })
                  )}
                </div>
              </div>

              {/* Categorized Service Sections */}
              {[
                { title: 'Web Servers', ids: ['nginx', 'apache', 'caddy'] },
                { title: 'Databases & Caches', ids: ['mysql', 'mariadb', 'postgresql', 'redis'] },
                { title: 'Mail & Object Storage', ids: ['mailpit', 'minio'] },
              ].map((section) => {
                const sectionServices = services.filter((s) => section.ids.includes(s.vendor));
                return (
                  <div key={section.title} className="space-y-2.5">
                    <h2 className="text-xs font-semibold uppercase tracking-wider text-zinc-400">
                      {section.title}
                    </h2>
                    <div className="grid grid-cols-1 gap-3 md:grid-cols-2 lg:grid-cols-3">
                      {sectionServices.map((svc) => {
                        const inStack = serviceStack.includes(svc.vendor);
                        return (
                          <div
                            key={svc.vendor}
                            draggable
                            onDragStart={() => setDraggedService(svc.vendor)}
                            className="flex cursor-grab items-center justify-between rounded-xl border border-zinc-800 bg-zinc-900/60 p-4 transition hover:border-zinc-700 active:cursor-grabbing"
                          >
                            <div className="flex items-center gap-2.5">
                              <GripVertical className="h-4 w-4 text-zinc-600" />
                              <div>
                                <div className="flex items-center gap-2 font-medium capitalize">
                                  <span>{svc.vendor}</span>
                                  <span
                                    className={`h-2 w-2 rounded-full ${
                                      svc.running ? 'bg-emerald-400' : 'bg-zinc-600'
                                    }`}
                                  />
                                </div>
                                <div className="text-xs text-zinc-400">
                                  {svc.version ? `v${svc.version}` : 'Not configured'} • Port{' '}
                                  {svc.port ?? '-'}
                                </div>
                              </div>
                            </div>
                            <div className="flex items-center gap-1.5">
                              {!inStack && (
                                <button
                                  onClick={() => addToStack(svc.vendor)}
                                  title="Add to Modular Play Stack"
                                  className="rounded-lg border border-zinc-700 p-1.5 text-zinc-400 hover:bg-zinc-800 hover:text-amber-300"
                                >
                                  <Plus className="h-3.5 w-3.5" />
                                </button>
                              )}
                              <button
                                onClick={() => toggleService(svc.vendor, svc.running)}
                                className={`inline-flex items-center gap-1.5 rounded-lg px-3 py-1.5 text-xs font-medium ${
                                  svc.running
                                    ? 'bg-rose-500/20 text-rose-300 hover:bg-rose-500/30'
                                    : 'bg-emerald-500/20 text-emerald-300 hover:bg-emerald-500/30'
                                }`}
                              >
                                {svc.running ? (
                                  <Square className="h-3.5 w-3.5" />
                                ) : (
                                  <Play className="h-3.5 w-3.5" />
                                )}
                                {svc.running ? 'Stop' : 'Start'}
                              </button>
                            </div>
                          </div>
                        );
                      })}
                    </div>
                  </div>
                );
              })}

              {/* Auto Virtual Hosts Section */}
              <div className="space-y-2.5">
                <h2 className="text-xs font-semibold uppercase tracking-wider text-zinc-400">
                  Auto Virtual Hosts (*.test)
                </h2>
                <div className="rounded-xl border border-zinc-800 bg-zinc-900/50">
                  {vhosts.length === 0 ? (
                    <div className="p-4 text-xs text-zinc-500">
                      Click "Sync *.test VHosts" to scan projects inside www/.
                    </div>
                  ) : (
                    <div className="divide-y divide-zinc-800">
                      {vhosts.map((vh) => (
                        <div key={vh.domain} className="flex items-center justify-between px-4 py-2.5 text-xs">
                          <div>
                            <span className="font-mono font-semibold text-amber-300">{vh.domain}</span>
                            <span className="ml-3 font-mono text-zinc-400">{vh.root_path}</span>
                          </div>
                          {vh.ssl_enabled && (
                            <span className="rounded bg-emerald-500/20 px-2 py-0.5 text-[10px] font-medium text-emerald-300">
                              HTTPS SSL
                            </span>
                          )}
                        </div>
                      ))}
                    </div>
                  )}
                </div>
              </div>
            </div>
          )}

          {activeTab === 'vendors' && (
            <div className="space-y-4">
              <div className="flex flex-wrap items-center justify-between gap-3">
                <div>
                  <h1 className="text-xl font-semibold">Vendor Manager (Latest → Oldest)</h1>
                  <p className="text-xs text-zinc-400">
                    Fetch real-time versions via API (descending) and cache locally in usr/vendor-cache.json
                  </p>
                </div>
                <button
                  onClick={() => syncAllVendors(true)}
                  disabled={syncingAllVendors}
                  className="inline-flex items-center gap-2 rounded-lg border border-zinc-700 bg-zinc-900 px-3 py-1.5 text-xs font-medium hover:bg-zinc-800 disabled:opacity-50"
                >
                  {syncingAllVendors ? (
                    <Loader2 className="h-3.5 w-3.5 animate-spin text-amber-400" />
                  ) : (
                    <RefreshCw className="h-3.5 w-3.5" />
                  )}
                  {syncingAllVendors ? 'Loading All Vendors...' : 'Refresh All Cache'}
                </button>
              </div>

              {syncingAllVendors && (
                <div className="rounded-xl border border-amber-500/30 bg-amber-500/10 p-3">
                  <div className="flex items-center justify-between text-xs text-amber-300">
                    <span className="flex items-center gap-2 font-medium">
                      <Loader2 className="h-3.5 w-3.5 animate-spin" />
                      {syncProgress
                        ? `Loading ${syncProgress.vendor} (${syncProgress.completed}/${syncProgress.total})...`
                        : 'Loading all vendor versions from official APIs...'}
                    </span>
                    <span className="font-mono">
                      {syncProgress
                        ? `${Math.round((syncProgress.completed / Math.max(syncProgress.total, 1)) * 100)}%`
                        : '0%'}
                    </span>
                  </div>
                  <div className="mt-2 h-1.5 w-full overflow-hidden rounded-full bg-zinc-800">
                    <div
                      className="h-full bg-amber-500 transition-all duration-300"
                      style={{
                        width: `${
                          syncProgress
                            ? Math.round((syncProgress.completed / Math.max(syncProgress.total, 1)) * 100)
                            : 10
                        }%`,
                      }}
                    />
                  </div>
                </div>
              )}

              <div className="flex flex-wrap gap-2">
                {vendors.map((v) => {
                  const cachedCount = vendorVersionsMap[v.id]?.length;
                  return (
                    <button
                      key={v.id}
                      onClick={() => handleFetchVersions(v.id)}
                      className={`inline-flex items-center gap-1.5 rounded-lg border px-3 py-1.5 text-xs font-medium transition ${
                        selectedVendor === v.id
                          ? 'border-amber-500 bg-amber-500/15 text-amber-300'
                          : 'border-zinc-800 bg-zinc-900 text-zinc-300 hover:border-zinc-700'
                      }`}
                    >
                      <span>{v.display_name}</span>
                      {cachedCount !== undefined ? (
                        <span className="rounded bg-zinc-800 px-1.5 py-0.5 font-mono text-[10px] text-zinc-400">
                          {cachedCount}
                        </span>
                      ) : syncingAllVendors ? (
                        <Loader2 className="h-3 w-3 animate-spin text-zinc-500" />
                      ) : null}
                    </button>
                  );
                })}
              </div>

              <div className="rounded-xl border border-zinc-800 bg-zinc-900/50">
                <div className="flex flex-wrap items-center justify-between gap-2 border-b border-zinc-800 px-4 py-3">
                  <div className="text-sm font-medium">
                    {loadingVersions
                      ? `Fetching ${selectedVendor} releases from API...`
                      : `${selectedVendor} Releases (${releases.length} versions, latest → oldest)`}
                  </div>
                  <div className="relative">
                    <Search className="pointer-events-none absolute left-2.5 top-2 h-3.5 w-3.5 text-zinc-500" />
                    <input
                      value={versionSearch}
                      onChange={(e) => setVersionSearch(e.target.value)}
                      placeholder="Filter version or lts..."
                      className="rounded-lg border border-zinc-700 bg-zinc-950 py-1.5 pl-8 pr-3 text-xs focus:border-amber-500 focus:outline-none"
                    />
                  </div>
                </div>
                <div className="max-h-[460px] divide-y divide-zinc-800/70 overflow-auto">
                  {releases
                    .filter((rel) => {
                      const q = versionSearch.trim().toLowerCase();
                      if (!q) return true;
                      if (q === 'lts') return rel.lts;
                      return rel.version.toLowerCase().includes(q);
                    })
                    .map((rel) => (
                    <div
                      key={rel.version}
                      className="flex items-center justify-between px-4 py-2.5 text-sm hover:bg-zinc-800/40"
                    >
                      <div className="flex items-center gap-3">
                        <span className="font-mono font-medium">{rel.version}</span>
                        {rel.lts && (
                          <span className="rounded bg-emerald-500/20 px-1.5 py-0.5 text-[10px] font-semibold text-emerald-300">
                            LTS
                          </span>
                        )}
                        {rel.eol && (
                          <span className="rounded bg-zinc-700/60 px-1.5 py-0.5 text-[10px] text-zinc-400">
                            EOL
                          </span>
                        )}
                        {rel.release_date && (
                          <span className="text-xs text-zinc-500">{rel.release_date}</span>
                        )}
                      </div>
                      <div className="flex items-center gap-2">
                        <button
                          onClick={() => handleInstallViaTerminal(rel)}
                          className="inline-flex items-center gap-1 rounded-md border border-zinc-700 px-2.5 py-1 text-xs text-zinc-300 hover:bg-zinc-800"
                        >
                          <Terminal className="h-3.5 w-3.5" /> Terminal Portable
                        </button>
                        {rel.download_url && (
                          <button
                            onClick={() =>
                              tauriInvoke('install_vendor_release', {
                                vendor: selectedVendor,
                                release: rel,
                              })
                            }
                            className="inline-flex items-center gap-1 rounded-md bg-amber-500 px-2.5 py-1 text-xs font-medium text-zinc-950 hover:bg-amber-400"
                          >
                            <Download className="h-3.5 w-3.5" /> Install
                          </button>
                        )}
                      </div>
                    </div>
                  ))}
                </div>
              </div>
            </div>
          )}

          {activeTab === 'docker' && (
            <div className="space-y-4">
              <div className="flex items-center justify-between">
                <h1 className="text-xl font-semibold">Docker Studio</h1>
                <button
                  onClick={refreshDocker}
                  className="inline-flex items-center gap-2 rounded-lg border border-zinc-700 bg-zinc-900 px-3 py-1.5 text-sm hover:bg-zinc-800"
                >
                  <RefreshCw className="h-4 w-4" /> Sync Daemon
                </button>
              </div>
              <div className="rounded-xl border border-zinc-800 bg-zinc-900/50">
                <div className="divide-y divide-zinc-800">
                  {containers.length === 0 ? (
                    <div className="p-6 text-center text-sm text-zinc-500">
                      No containers found (or Docker daemon not connected).
                    </div>
                  ) : (
                    containers.map((c) => (
                      <div key={c.id} className="flex items-center justify-between px-4 py-3">
                        <div>
                          <div className="font-medium">{c.names.join(', ') || c.id.slice(0, 12)}</div>
                          <div className="text-xs text-zinc-400">
                            {c.image} • {c.status}
                          </div>
                        </div>
                        <div className="flex gap-2">
                          <button
                            onClick={() =>
                              tauriInvoke('docker_container_action', {
                                id: c.id,
                                action: c.state === 'running' ? 'stop' : 'start',
                              }).then(refreshDocker)
                            }
                            className="rounded-md border border-zinc-700 px-2.5 py-1 text-xs hover:bg-zinc-800"
                          >
                            {c.state === 'running' ? 'Stop' : 'Start'}
                          </button>
                        </div>
                      </div>
                    ))
                  )}
                </div>
              </div>
            </div>
          )}

          {activeTab === 'api' && (
            <div className="flex h-full flex-col gap-4">
              <div className="flex items-center justify-between">
                <div>
                  <h1 className="text-xl font-semibold">API Studio (Bruno Engine)</h1>
                  <p className="text-xs text-zinc-400">
                    Design, test, and document APIs using .bru collections
                  </p>
                </div>
                <button
                  onClick={() => setApiSubTab('docs')}
                  className="inline-flex items-center gap-1.5 rounded-lg border border-zinc-700 px-3 py-1.5 text-xs hover:bg-zinc-800"
                >
                  <FileText className="h-3.5 w-3.5" /> View Docs
                </button>
              </div>

              {/* URL Bar */}
              <div className="flex gap-2">
                <select
                  value={apiReq.method}
                  onChange={(e) =>
                    setApiReq({ ...apiReq, method: e.target.value as BruRequest['method'] })
                  }
                  className="rounded-lg border border-zinc-700 bg-zinc-900 px-3 py-2 text-sm font-semibold text-amber-400"
                >
                  {['GET', 'POST', 'PUT', 'PATCH', 'DELETE', 'HEAD', 'OPTIONS'].map((m) => (
                    <option key={m} value={m}>
                      {m}
                    </option>
                  ))}
                </select>
                <input
                  value={apiReq.url}
                  onChange={(e) => setApiReq({ ...apiReq, url: e.target.value })}
                  placeholder="https://api.example.test/v1/users"
                  className="flex-1 rounded-lg border border-zinc-700 bg-zinc-900 px-3 py-2 font-mono text-sm focus:border-amber-500 focus:outline-none"
                />
                <button
                  onClick={handleExecuteRequest}
                  className="inline-flex items-center gap-2 rounded-lg bg-amber-500 px-4 py-2 text-sm font-semibold text-zinc-950 hover:bg-amber-400"
                >
                  <Send className="h-4 w-4" /> Send
                </button>
              </div>

              {/* Request Tabs */}
              <div className="flex gap-4 border-b border-zinc-800 text-xs font-medium">
                {(['params', 'headers', 'body', 'tests', 'docs'] as const).map((t) => (
                  <button
                    key={t}
                    onClick={() => setApiSubTab(t)}
                    className={`border-b-2 pb-2 uppercase tracking-wider ${
                      apiSubTab === t
                        ? 'border-amber-500 text-amber-400'
                        : 'border-transparent text-zinc-400 hover:text-zinc-200'
                    }`}
                  >
                    {t}
                  </button>
                ))}
              </div>

              <div className="grid flex-1 grid-cols-1 gap-4 lg:grid-cols-2">
                <div className="rounded-xl border border-zinc-800 bg-zinc-900/50 p-4">
                  {apiSubTab === 'body' && (
                    <textarea
                      value={apiReq.body}
                      onChange={(e) =>
                        setApiReq({ ...apiReq, body_mode: 'json', body: e.target.value })
                      }
                      placeholder='{"key": "value"}'
                      className="h-64 w-full resize-none bg-transparent font-mono text-xs focus:outline-none"
                    />
                  )}
                  {apiSubTab === 'tests' && (
                    <textarea
                      value={apiReq.tests}
                      onChange={(e) => setApiReq({ ...apiReq, tests: e.target.value })}
                      className="h-64 w-full resize-none bg-transparent font-mono text-xs focus:outline-none"
                    />
                  )}
                  {apiSubTab === 'docs' && (
                    <textarea
                      value={apiReq.docs}
                      onChange={(e) => setApiReq({ ...apiReq, docs: e.target.value })}
                      className="h-64 w-full resize-none bg-transparent font-mono text-xs focus:outline-none"
                    />
                  )}
                  {(apiSubTab === 'params' || apiSubTab === 'headers') && (
                    <div className="text-xs text-zinc-400">
                      {(apiSubTab === 'params' ? apiReq.query : apiReq.headers).map((kv, idx) => (
                        <div key={idx} className="mb-2 flex gap-2 font-mono">
                          <span className="rounded bg-zinc-800 px-2 py-1">{kv.key}</span>
                          <span className="rounded bg-zinc-800 px-2 py-1 text-zinc-300">
                            {kv.value}
                          </span>
                        </div>
                      ))}
                    </div>
                  )}
                </div>

                <div className="rounded-xl border border-zinc-800 bg-zinc-900/50 p-4">
                  <div className="mb-2 flex items-center justify-between text-xs text-zinc-400">
                    <span>Response</span>
                    {apiRes && (
                      <span className="font-mono text-emerald-400">
                        {apiRes.status} {apiRes.status_text} • {apiRes.duration_ms}ms •{' '}
                        {apiRes.size_bytes}B
                      </span>
                    )}
                  </div>
                  <pre className="max-h-64 overflow-auto font-mono text-xs text-zinc-300">
                    {apiRes ? apiRes.body : 'Send a request to inspect the response.'}
                  </pre>
                </div>
              </div>
            </div>
          )}

          {activeTab === 'servers' && (
            <div className="space-y-6">
              <div>
                <h1 className="text-xl font-semibold">Remote Server Environments</h1>
                <p className="text-xs text-zinc-400">
                  Connect to staging/production servers via SSH, sync .env into Bruno API Studio, and open local port tunnels
                </p>
              </div>

              {/* Add / Connect Server Form */}
              <div className="grid grid-cols-1 gap-3 rounded-xl border border-zinc-800 bg-zinc-900/50 p-4 md:grid-cols-3">
                <input
                  value={serverForm.name}
                  onChange={(e) => setServerForm({ ...serverForm, name: e.target.value })}
                  placeholder="Server Name (e.g. Production VPS)"
                  className="rounded-lg border border-zinc-700 bg-zinc-950 px-3 py-2 text-xs"
                />
                <input
                  value={serverForm.host}
                  onChange={(e) => setServerForm({ ...serverForm, host: e.target.value })}
                  placeholder="Host / IP (e.g. 203.0.113.10)"
                  className="rounded-lg border border-zinc-700 bg-zinc-950 px-3 py-2 text-xs"
                />
                <div className="flex gap-2">
                  <input
                    value={serverForm.username}
                    onChange={(e) => setServerForm({ ...serverForm, username: e.target.value })}
                    placeholder="SSH User"
                    className="w-1/2 rounded-lg border border-zinc-700 bg-zinc-950 px-3 py-2 text-xs"
                  />
                  <input
                    type="number"
                    value={serverForm.port}
                    onChange={(e) => setServerForm({ ...serverForm, port: Number(e.target.value) || 22 })}
                    placeholder="Port"
                    className="w-1/2 rounded-lg border border-zinc-700 bg-zinc-950 px-3 py-2 text-xs"
                  />
                </div>
                <input
                  value={serverForm.remote_project_path}
                  onChange={(e) =>
                    setServerForm({ ...serverForm, remote_project_path: e.target.value })
                  }
                  placeholder="Remote Path (e.g. /var/www/myapp)"
                  className="rounded-lg border border-zinc-700 bg-zinc-950 px-3 py-2 font-mono text-xs"
                />
                <input
                  value={serverForm.remote_env_file}
                  onChange={(e) => setServerForm({ ...serverForm, remote_env_file: e.target.value })}
                  placeholder="Env File (e.g. .env)"
                  className="rounded-lg border border-zinc-700 bg-zinc-950 px-3 py-2 font-mono text-xs"
                />
                <button
                  onClick={async () => {
                    if (!serverForm.host) return;
                    const profile = { ...serverForm, id: serverForm.id || `srv-${Date.now()}` };
                    const list = await tauriInvoke<RemoteServerProfile[]>('remote_save_server', {
                      profile,
                    });
                    setServers(list);
                    setServerForm({ ...serverForm, id: '', host: '' });
                  }}
                  className="rounded-lg bg-amber-500 px-3 py-2 text-xs font-semibold text-zinc-950 hover:bg-amber-400"
                >
                  Save Server Profile
                </button>
              </div>

              {/* Saved Servers List */}
              <div className="space-y-3">
                {servers.map((srv) => {
                  const st = serverStatuses[srv.id];
                  return (
                    <div
                      key={srv.id}
                      className="flex flex-wrap items-center justify-between gap-4 rounded-xl border border-zinc-800 bg-zinc-900/50 p-4"
                    >
                      <div>
                        <div className="flex items-center gap-2 font-medium">
                          <span>{srv.name}</span>
                          {st && (
                            <span
                              className={`rounded px-1.5 py-0.5 text-[10px] ${
                                st.reachable
                                  ? 'bg-emerald-500/20 text-emerald-300'
                                  : 'bg-rose-500/20 text-rose-300'
                              }`}
                            >
                              {st.reachable ? `Online (${st.hostname ?? ''})` : 'Unreachable'}
                            </span>
                          )}
                        </div>
                        <div className="mt-1 font-mono text-xs text-zinc-400">
                          ssh://{srv.username}@{srv.host}:{srv.port} • {srv.remote_project_path}/
                          {srv.remote_env_file}
                        </div>
                      </div>
                      <div className="flex flex-wrap gap-2">
                        <button
                          onClick={async () => {
                            const res = await tauriInvoke<RemoteConnectionStatus>(
                              'remote_test_connection',
                              { profile: srv },
                            );
                            setServerStatuses((prev) => ({ ...prev, [srv.id]: res }));
                          }}
                          className="rounded-md border border-zinc-700 px-2.5 py-1 text-xs hover:bg-zinc-800"
                        >
                          Test SSH
                        </button>
                        <button
                          onClick={async () => {
                            const vars = await tauriInvoke<Record<string, string>>(
                              'remote_pull_env',
                              { profile: srv, syncToBrunoEnv: true },
                            );
                            setPulledEnv(vars);
                            setStatusMessage(`Synced ${Object.keys(vars).length} env vars to Bruno`);
                          }}
                          className="rounded-md bg-amber-500/20 px-2.5 py-1 text-xs font-medium text-amber-300 hover:bg-amber-500/30"
                        >
                          Pull .env → Bruno
                        </button>
                        <button
                          onClick={async () => {
                            const tunnel = await tauriInvoke<TunnelInfo>('remote_start_tunnel', {
                              profile: srv,
                              localPort: 13306,
                              remoteHost: '127.0.0.1',
                              remotePort: 3306,
                            });
                            setTunnels((prev) => [...prev, tunnel]);
                          }}
                          className="rounded-md border border-zinc-700 px-2.5 py-1 text-xs hover:bg-zinc-800"
                        >
                          Tunnel :13306→3306
                        </button>
                      </div>
                    </div>
                  );
                })}
              </div>

              {tunnels.length > 0 && (
                <div className="rounded-xl border border-zinc-800 bg-zinc-900/50 p-4">
                  <div className="mb-2 text-xs font-medium text-zinc-400">ACTIVE SSH TUNNELS</div>
                  {tunnels.map((t) => (
                    <div key={t.id} className="flex items-center justify-between py-1 font-mono text-xs">
                      <span>
                        127.0.0.1:{t.local_port} → {t.remote_host}:{t.remote_port}
                      </span>
                      <button
                        onClick={async () => {
                          await tauriInvoke('remote_stop_tunnel', { tunnelId: t.id });
                          setTunnels((prev) => prev.filter((x) => x.id !== t.id));
                        }}
                        className="text-rose-400 hover:underline"
                      >
                        Close
                      </button>
                    </div>
                  ))}
                </div>
              )}

              {pulledEnv && (
                <div className="rounded-xl border border-zinc-800 bg-zinc-950 p-4">
                  <div className="mb-2 text-xs font-medium text-emerald-400">
                    SYNCED SERVER .ENV VARIABLES
                  </div>
                  <pre className="max-h-48 overflow-auto font-mono text-xs text-zinc-300">
                    {Object.entries(pulledEnv)
                      .map(([k, v]) => `${k}=${v}`)
                      .join('\n')}
                  </pre>
                </div>
              )}
            </div>
          )}

          {activeTab === 'terminal' && (
            <div className="space-y-4">
              <h1 className="text-xl font-semibold">Integrated Cross-Platform Terminal</h1>
              <p className="text-xs text-zinc-400">
                Runs portable archive installs & commands with isolated ZestEnv active vendor PATH.
              </p>
              <div className="rounded-xl border border-zinc-800 bg-black p-4 font-mono text-xs text-emerald-400">
                <div>$ # ZestEnv PTY Shell ready ({envRoot})</div>
                {terminalCmdPreview && (
                  <div className="mt-2 text-amber-300">$ {terminalCmdPreview}</div>
                )}
              </div>
            </div>
          )}
        </div>
      </main>
    </div>
  );
}
