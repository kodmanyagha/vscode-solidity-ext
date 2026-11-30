(function () {
  const api = acquireVsCodeApi();
  const app = document.getElementById('app');
  let state = null;
  const outputs = {};

  function escapeHtml(text) {
    return String(text).replace(/[&<>"']/g, (character) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[character]);
  }

  function short(address) {
    return address.slice(0, 8) + '…' + address.slice(-6);
  }

  function readCommon() {
    return {
      account: document.getElementById('account')?.value ?? '',
      amount: document.getElementById('amount')?.value ?? '0',
      unit: document.getElementById('unit')?.value ?? 'wei',
      gas: document.getElementById('gas')?.value ?? '',
    };
  }

  function rememberFields() {
    const fields = {};
    document.querySelectorAll('input, select').forEach((element) => {
      if (element.id) fields[element.id] = element.value;
    });
    return fields;
  }

  function restoreFields(fields) {
    Object.entries(fields).forEach(([id, value]) => {
      const element = document.getElementById(id);
      if (element && element.tagName === 'INPUT') element.value = value;
      if (element && element.tagName === 'SELECT' && [...element.options].some((option) => option.value === value)) element.value = value;
    });
  }

  function environmentHtml() {
    const rpc = state.environment.kind === 'rpc';
    return `<h3>Environment</h3>
      <div class="row"><select id="envKind">
        <option value="anvil" ${rpc ? '' : 'selected'}>Local VM (anvil)</option>
        <option value="rpc" ${rpc ? 'selected' : ''}>Custom RPC</option></select>
        <button class="fixed" data-action="connect">${state.connected ? 'Reconnect' : 'Connect'}</button></div>
      <input id="envUrl" placeholder="http://127.0.0.1:8545" value="${escapeHtml(state.environment.url || '')}" style="margin-top:4px;${rpc ? '' : 'display:none'}">
      <div class="muted" style="margin-top:4px">${state.connected ? `Connected · chain ${escapeHtml(state.chainId)} · ${escapeHtml(state.url)}` : 'Not connected'}</div>`;
  }

  function accountHtml() {
    if (!state.connected) return '';
    const options = state.accounts.map((item) => `<option value="${item.address}">${short(item.address)} (${Number(item.balance).toFixed(3)} ETH)</option>`).join('');
    return `<label>Account</label><select id="account">${options}</select>
      <div class="row" style="margin-top:6px">
        <div><label>Gas limit</label><input id="gas" placeholder="auto"></div>
        <div><label>Value</label><div class="row"><input id="amount" value="0"><select id="unit" class="fixed" style="width:auto"><option>wei</option><option>gwei</option><option>ether</option></select></div></div>
      </div>`;
  }

  function contractHtml() {
    const options = state.contracts.map((item) => `<option value="${escapeHtml(item.key)}" ${item.key === state.selected ? 'selected' : ''}>${escapeHtml(item.name)} — ${escapeHtml(item.file || '')}</option>`).join('');
    const selected = state.contracts.find((item) => item.key === state.selected);
    const inputs = (selected?.inputs ?? []).map((input, position) => `<label>${escapeHtml(input.name || 'arg' + position)} <span class="muted">${escapeHtml(input.type)}</span></label><input class="ctor" data-index="${position}">`).join('');
    return `<h3>Contract</h3>
      <div class="row"><select id="contract">${options || '<option>— compile first —</option>'}</select>
        <button class="fixed secondary" data-action="compile">Compile</button></div>
      <div class="muted">${state.solcVersion ? 'solc ' + escapeHtml(state.solcVersion) : ''}</div>
      ${inputs}
      <div class="row" style="margin-top:8px"><button data-action="deploy" ${state.connected && selected ? '' : 'disabled'}>Deploy</button>
        <input id="atAddress" placeholder="At address 0x…"><button class="fixed secondary" data-action="atAddress" ${state.connected && selected ? '' : 'disabled'}>At Address</button></div>`;
  }

  function functionHtml(contract, item) {
    const kind = item.mutability === 'view' || item.mutability === 'pure' ? 'view' : item.mutability === 'payable' ? 'payable' : 'write';
    const fields = item.inputs.map((input, position) => `<input class="arg" data-index="${position}" placeholder="${escapeHtml((input.name || 'arg' + position) + ' ' + input.type)}">`).join('');
    const out = outputs[contract.id + ':' + item.signature];
    return `<div class="fn" data-id="${contract.id}" data-signature="${escapeHtml(item.signature)}">
      <div class="row"><button class="${kind}" data-action="run">${escapeHtml(item.name)}</button><div>${fields}</div></div>
      ${out ? `<div class="out ${out.failed ? 'error' : ''}">${escapeHtml(out.text)}</div>` : ''}</div>`;
  }

  function deployedHtml() {
    if (state.deployed.length === 0) return '';
    const cards = state.deployed.map((contract) => `<div class="card"><div class="head">
        <div><strong>${escapeHtml(contract.name)}</strong> <span class="muted mono">${short(contract.address)}</span></div>
        <div><button class="secondary" data-action="copy" data-text="${contract.address}">Copy</button>
        <button class="secondary" data-action="remove" data-id="${contract.id}">×</button></div></div>
        <div class="body">${contract.functions.map((item) => functionHtml(contract, item)).join('') || '<span class="muted">No functions</span>'}</div></div>`).join('');
    return `<h3>Deployed contracts</h3>${cards}`;
  }

  function historyHtml() {
    if (state.history.length === 0) return '';
    const items = state.history.map((item) => `<div class="history ${item.status}">
      <div><strong>${escapeHtml(item.title)}</strong> ${item.gasUsed ? `<span class="pill">gas ${escapeHtml(item.gasUsed)}</span>` : ''}</div>
      <div class="mono">${escapeHtml(item.detail)}</div>
      ${(item.logs || []).map((log) => `<div class="mono muted">↳ ${escapeHtml(log)}</div>`).join('')}
      ${item.hash ? `<div class="muted mono">${escapeHtml(item.hash)} <a href="#" data-action="debug" data-hash="${item.hash}">debug</a></div>` : ''}</div>`).join('');
    return `<div class="row"><h3 style="flex:1">Transactions</h3><button class="fixed secondary" data-action="clearHistory">Clear</button></div>${items}`;
  }

  function render() {
    const fields = rememberFields();
    app.innerHTML = `${state.busy ? `<div class="busy">${escapeHtml(state.busy)}…</div>` : ''}
      ${environmentHtml()}${accountHtml()}${contractHtml()}${deployedHtml()}${historyHtml()}`;
    restoreFields(fields);
  }

  function values(selector, container) {
    return [...container.querySelectorAll(selector)].sort((left, right) => left.dataset.index - right.dataset.index).map((element) => element.value);
  }

  document.addEventListener('change', (event) => {
    if (event.target.id === 'envKind') {
      document.getElementById('envUrl').style.display = event.target.value === 'rpc' ? '' : 'none';
    }
    if (event.target.id === 'contract') api.postMessage({ type: 'select', key: event.target.value });
  });

  document.addEventListener('click', (event) => {
    const target = event.target.closest('[data-action]');
    if (!target) return;
    event.preventDefault();
    const action = target.dataset.action;
    if (action === 'connect') api.postMessage({ type: 'connect', kind: document.getElementById('envKind').value, url: document.getElementById('envUrl').value });
    if (action === 'compile') api.postMessage({ type: 'compile' });
    if (action === 'deploy') api.postMessage({ type: 'deploy', key: state.selected, args: values('.ctor', document), ...readCommon() });
    if (action === 'atAddress') api.postMessage({ type: 'atAddress', key: state.selected, address: document.getElementById('atAddress').value });
    if (action === 'remove') api.postMessage({ type: 'remove', id: Number(target.dataset.id) });
    if (action === 'copy') api.postMessage({ type: 'copy', text: target.dataset.text });
    if (action === 'clearHistory') api.postMessage({ type: 'clearHistory' });
    if (action === 'debug') api.postMessage({ type: 'debug', hash: target.dataset.hash });
    if (action === 'run') {
      const container = target.closest('.fn');
      api.postMessage({ type: 'run', id: Number(container.dataset.id), signature: container.dataset.signature, args: values('.arg', container), ...readCommon() });
    }
  });

  window.addEventListener('message', (event) => {
    const message = event.data;
    if (message.type === 'state') {
      state = message.state;
      render();
    }
    if (message.type === 'output') {
      outputs[message.id + ':' + message.signature] = { text: message.text, failed: message.failed };
      if (state) render();
    }
  });

  api.postMessage({ type: 'ready' });
})();
