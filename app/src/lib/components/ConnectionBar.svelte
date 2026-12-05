<script lang="ts">
  import type { ConnError } from '../types';
  import { connLabel } from '../status';
  // connected: Die jüngste Sitzung brachte eine Antwort des OVMS (stores.ts, Conn.ok). error:
  // Grund der jüngsten gescheiterten Sitzung; die Zeile von ssh steht im Tooltip, auch wenn
  // die Leiste keinen Grund nennt (unbekannte Ursache).
  let { connected, host, checking = false, checked = false, error = null }:
    { connected: boolean; host: string; checking?: boolean; checked?: boolean; error?: ConnError | null } = $props();
  const state = $derived(connected ? 'on' : checking ? 'wait' : 'off');
  const label = $derived(connLabel({ connected, checking, checked, host, error }));
  const title = $derived(!connected && !checking && checked && error?.detail ? error.detail : undefined);
</script>
<div class="bar">
  <div class="logo">✶</div>
  <div><span class="title">Sternwarte 451ED</span> <span class="tag">Fehlerdolmetscher</span></div>
  <div class="conn {state}" {title}><span class="led"></span> {label}</div>
</div>
<style>
  .bar { display:flex; align-items:center; gap:12px; padding:14px 18px; background:var(--card); border-bottom:1px solid var(--border); flex-wrap:wrap; }
  .logo { width:34px;height:34px;border-radius:10px;background:var(--accent-area);display:flex;align-items:center;justify-content:center;color:#fff;font-size:18px; }
  .title { font-weight:800; font-size:15px; } .tag { font-size:11px; color:var(--muted); background:#eef7f5; border-radius:12px; padding:2px 8px; }
  .conn { margin-left:auto; font-size:12px; font-weight:700; display:flex; align-items:center; gap:6px; min-width:0; text-align:right; }
  .conn.on { color:var(--ok); } .conn.off { color:var(--muted); } .conn.wait { color:var(--warn); }
  .led { width:9px;height:9px;border-radius:50%;background:currentColor; flex:none; }
</style>
