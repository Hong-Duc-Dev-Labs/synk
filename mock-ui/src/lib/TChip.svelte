<script lang="ts">
  import { tcls, tTitle } from './frames';
  let { kind, t, label = '' }: { kind: string; t: number | null; label?: string } = $props();
</script>
<span class="tchip {tcls(kind, t)}" title={tTitle(kind, t)}><i></i>{t == null ? (label ? 'nhiệt —' : '—') : label + t.toFixed(0) + '°C'}</span>
