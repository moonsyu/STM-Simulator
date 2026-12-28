// What the page finds on `window` before its own scripts run: the desktop side of the app (rust/stm-desktop), by the
// names src/ uses. Called with what this start is about ({startScreen, storage}).
(start => {
  if (location.host !== 'tauri.localhost') return;
  const ask = (channel, args) => window.__TAURI_INTERNALS__.invoke('desk', {channel, args});
  // A file comes as bytes: the length of its name, the name, then the content.
  const file = buffer => {
    const length = new DataView(buffer).getUint32(0, true), bytes = new Uint8Array(buffer, 4 + length);
    return length ? {name: new TextDecoder().decode(new Uint8Array(buffer, 4, length)), bytes} : bytes;
  };
  const invoke = async (channel, ...args) => {
    let answer;
    try { answer = await ask(channel, args.map(value => value ?? null)); }
    catch (error) { throw new Error(String(error?.message ?? error)); }
    return answer instanceof ArrayBuffer ? file(answer) : answer;
  };
  const listeners = {'native:event': new Set(), 'update:state': new Set()};
  const on = name => callback => { const own = data => callback(data); listeners[name].add(own); return () => listeners[name].delete(own); };
  const expose = (name, value) => Object.defineProperty(window, name, {value: Object.freeze(value), enumerable: true});

  expose('localDiagnostics', {record: input => invoke('diagnostics:record', input)});
  const group = (prefix, names) => Object.fromEntries(names.map(name => [name, (...args) => invoke(prefix + ':' + name, ...args)]));
  expose('appUpdates', {...group('update', ['state', 'check', 'download', 'configure', 'releases', 'install']), onState: on('update:state')});
  expose('nativeIde', {...group('native', ['settings', 'detect', 'configure', 'probe', 'install-plan', 'install-tools', 'install-cancel', 'choose-tool', 'build', 'run', 'run-boards', 'debug', 'stop', 'action', 'inspect', 'evaluate', 'memory', 'breakpoints', 'input', 'language', 'language-stop', 'language-query', 'artifacts', 'terminal-open', 'terminal-input', 'terminal-close', 'elf', 'boards', 'sdk-definition', 'sdk-names', 'sdk-members', 'sdk-file', 'sdk-relative']), onEvent: on('native:event')});
  expose('desktop', {
    startScreen: start.startScreen,
    openElf: () => invoke('firmware:open-elf'), importFirmware: folder => invoke('firmware:import', folder === true),
    exportMain: text => invoke('firmware:export-main', text), exportIoc: (text, name) => invoke('firmware:export-ioc', text, name),
    exportColorscheme: text => invoke('colorscheme:export', text), exportPreferences: text => invoke('preferences:export', text), exportCsv: text => invoke('waveform:export', text),
    projectDefaults: () => invoke('workspace:defaults'), recentProjects: () => invoke('workspace:recent'), forgetProject: directory => invoke('workspace:forget', directory), openRecentProject: directory => invoke('workspace:open-recent', directory),
    chooseProjectParent: () => invoke('workspace:choose-parent'), createWorkspace: data => invoke('workspace:create', data), openWorkspace: () => invoke('workspace:open'),
    checkWorkspace: () => invoke('workspace:check'), reloadWorkspace: () => invoke('workspace:reload'), overwriteWorkspace: text => invoke('workspace:overwrite', text), saveWorkspace: text => invoke('workspace:save', text), clearWorkspace: () => invoke('workspace:clear'),
    save: text => invoke('project:save', text), open: () => invoke('project:open'), openMany: () => invoke('project:open-many'),
    startWindow: on => invoke('window:start-screen', !!on)
  });

  // What the app calls in the page.
  Object.defineProperty(window, '__stm', {value: Object.freeze({
    tell(name, data) { for (const own of listeners[name]) try { own(data); } catch (error) { reportError(error); } },
    // The window is to close. The page saves its draft in `beforeunload`, as when a browser's page goes away; it may
    // refuse (the draft could not be saved).
    leave() {
      const event = new Event('beforeunload', {cancelable: true});
      window.dispatchEvent(event);
      if (event.defaultPrevented) return false;
      window.dispatchEvent(new Event('pagehide'));
      return true;
    }
  })});

  // A panel's own window (src/popout.js): the app opens a blank page with the panel's name after the #, and nothing else.
  const open = window.open.bind(window);
  window.open = (url, name, features) => {
    if (url || !/^stm-unit-\w+$/.test(name)) return null;
    const child = open('about:blank#' + name, name, features);
    if (child) child.focus = () => { void invoke('window:focus', name); };
    return child;
  };

  // The settings, layout and auto-saved circuit of the versions before 1.64 (Electron), once.
  if (start.storage) {
    for (const [key, value] of Object.entries(start.storage)) if (localStorage.getItem(key) === null) localStorage.setItem(key, value);
    void invoke('window:storage-moved');
  }
})
