<script lang="ts">
  import { ECO, openWeb } from './family';
</script>
{#each ECO as a (a.n)}<div class="er"><span class="ei"><img src={a.i} alt="" />{#if a.tag}<i>{a.tag}</i>{/if}</span>
  <div><b>{a.n}</b><small>{a.t}</small><small class="by">{a.by}</small></div>
  {#if a.me}<em>Đang dùng</em>{:else if a.u}<button onclick={() => openWeb(a.u!)} aria-label="Tải {a.n}" title={a.u}>Tải về</button>{:else}<em>Sắp có</em>{/if}</div>{/each}
<style>
  .er{display:flex;align-items:center;gap:12px;padding:9px 6px;border-radius:12px} .er + :global(.er){border-top:1px solid var(--line)}
  .ei{position:relative;width:44px;height:44px;flex:none} .ei img{width:44px;height:44px;border-radius:12px;object-fit:cover;display:block}
  .ei i{position:absolute;right:-4px;bottom:-4px;font:600 9px var(--ui);padding:2px 5px;border-radius:6px;background:var(--s3);color:var(--t1);border:2px solid var(--s2)}
  .er div{flex:1;min-width:0} b{display:block;font-size:13px;font-weight:600;color:var(--t1)} small{display:block;font-size:11px;color:var(--t2);margin-top:1px} .by{font-size:10px;color:var(--t3)}
  em{font-style:normal;font-size:11px;color:var(--t3)} button{all:unset;cursor:pointer;height:28px;padding:0 14px;border-radius:999px;background:var(--s3);color:var(--t1);font-size:11px;font-weight:600} button:hover{background:#32c879;color:#06140c} button:focus-visible{outline:2px solid #32c879}
</style>
