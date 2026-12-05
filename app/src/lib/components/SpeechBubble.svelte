<script lang="ts">let { text }: { text: string } = $props();</script>
<div class="speech">🛰️ <b>Dein smart sagt:</b> {text}</div>
<style>
  .speech { margin:14px 18px 0; background:var(--card); border:1px solid var(--border); border-radius:14px; border-bottom-left-radius:4px; padding:10px 14px; font-size:13px; color:#38455c; box-shadow:var(--shadow); display:inline-block; }
  b { color: var(--accent); }
</style>
