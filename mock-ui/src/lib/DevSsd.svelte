<script lang="ts">
  // Trang ổ Samsung T7 / T7 Shield trong tab Thiết bị: thẻ trên (trạng thái + tháo) và 3 thẻ chỉnh.
  import type { Snippet } from 'svelte';
  import { S, fmtBytes, vn } from './state.svelte';
  import { E } from './eject.svelte';
  import { CARD } from './devimg';
  import Lin from './Lin.svelte';
  import SsdQuick from './SsdQuick.svelte';
  import { X, ssdSet, tracked, track, driveOf, usedPct, isOff, ssdHeld, type SsdId } from './ssd.svelte';
  let { id, head }: { id: SsdId; head: Snippet } = $props();
  const x = $derived(X[id]), o = $derived(x.opt), d = $derived(driveOf(id)), on = $derived(tracked(id)), off = $derived(isOff(id)), u = $derived(usedPct(id)), held = $derived(ssdHeld(id));
  const COLORS = ['#32c879', '#64d5f0', '#d984f7', '#eb947f', '#f4ef2a'];
  const AUTO: ['fonts' | 'backup' | 'open', string, string, string][] = [
    ['fonts', 'font', 'Nạp font trên ổ', 'Cắm vào là dùng được, tháo ra tự gỡ'],
    ['backup', 'backup', 'Sao lưu trước khi tháo', 'Chép file mới, file đã sửa sang nơi lưu'],
    ['open', 'folder', 'Mở thư mục khi cắm', 'Mở ổ trong Explorer ngay khi nhận ổ'],
  ];
</script>

<section class="card dtop cp">
  <div class="dev"><div class="dtt">{@render head()}</div><img class="dimg" src={CARD[id]} alt="Samsung {x.model}" draggable="false" /></div>
  <div class="tq">
    <div class="tq-now"><span class="tq-dot" style="--c:{off ? 'var(--t3)' : o.color}"></span>
      <div><b>{off ? 'Đã ngắt' : `${u}%`}</b><span>{off ? 'có thể rút cáp' : d ? `còn trống ${fmtBytes(d.free)} · ${x.letter}: · ${x.link}` : x.cap}</span></div>
      <span class="sp"></span><SsdQuick {id} big /></div>
    <div class="cap"><i style="width:{u}%;background:{u >= o.full ? 'var(--warn)' : o.color}"></i><s style="left:{o.full}%" title="Mức báo gần đầy"></s></div>
    {#if held}<div class="note">{held} app đang giữ ổ này. Bấm Tháo, S.ynk sẽ dọn rồi tháo.</div>{/if}
    <div class="n4">
      <div class="tq-c"><span class="tq-k">Đang ghi</span><b>{on && !off ? vn(S.speed) : '0'} <em>MB/s</em></b></div>
      <div class="tq-c"><span class="tq-k">Đang đọc</span><b>{on && !off ? vn(S.read) : '0'} <em>MB/s</em></b></div>
      <div class="tq-c"><span class="tq-k">Nhiệt độ</span><b class:w={x.temp >= o.hot}>{x.temp} <em>°C</em></b></div>
      <div class="tq-c"><span class="tq-k">Tuổi thọ còn</span><b>{x.life} <em>%</em></b></div>
    </div>
    <div class="tq-wide" class:on><div class="lt"><b>{on ? 'S.ynk đang theo dõi ổ này' : 'Chưa theo dõi ổ này'}</b><em>Nút trượt, màn chấm và khay đi theo ổ được theo dõi</em></div>
      <button class="btn sm" disabled={on || E.phase !== 'live'} onclick={() => track(id)}>{on ? 'Đang theo dõi' : 'Theo dõi ổ này'}</button></div>
  </div>
</section>
<div class="g2">
  <section class="card cp" data-sec="auto"><h3><Lin k="power" />Khi cắm và tháo</h3>
    {#each AUTO as [k, ico, n, t]}<div class="ln"><Lin k={ico} /><div><b>{n}</b><span>{t}</span></div><button class="tg" class:on={o[k]} onclick={() => ssdSet(id, k, !o[k])} aria-label={n}></button></div>{/each}
    <div class="ln"><Lin k="clock" /><div><b>Nhắc tháo ổ cuối giờ</b><span>Báo ở góc màn hình nếu ổ vẫn đang cắm</span></div>
      <input type="time" value={o.remindAt} disabled={!o.remind} onchange={e => ssdSet(id, 'remindAt', e.currentTarget.value)} aria-label="Giờ nhắc" /><button class="tg" class:on={o.remind} onclick={() => ssdSet(id, 'remind', !o.remind)} aria-label="Nhắc tháo ổ"></button></div>
  </section>
  <div class="gcol">
    <section class="card cp" data-sec="main"><h3><Lin k="gear" />Tên và cảnh báo</h3>
      <div class="ln"><div><b>Tên gọi</b></div><input class="nick" value={o.nick} maxlength="24" onchange={e => ssdSet(id, 'nick', e.currentTarget.value.trim() || x.model)} aria-label="Tên gọi" /></div>
      <div class="ln"><div><b>Màu nhận biết</b></div><span class="cs">{#each COLORS as c}<button class:on={o.color === c} style="--c:{c}" onclick={() => ssdSet(id, 'color', c)} aria-label="Màu {c}"></button>{/each}</span></div>
      <div class="ln"><div><b>Báo nóng từ</b></div><input type="range" min="45" max="70" value={o.hot} oninput={e => ssdSet(id, 'hot', +e.currentTarget.value)} aria-label="Báo nóng từ" /><em>{o.hot} °C</em></div>
      <div class="ln"><div><b>Báo đầy từ</b></div><input type="range" min="70" max="98" value={o.full} oninput={e => ssdSet(id, 'full', +e.currentTarget.value)} aria-label="Báo đầy từ" /><em>{o.full}%</em></div>
    </section>
    <section class="card cp" data-sec="perf"><h3><Lin k="gauge" />Cách ghi và sức khoẻ</h3>
      <div class="ln"><div><b>Cách Windows ghi</b><span>{o.quick ? 'Rút nhanh an toàn hơn' : 'Ghi nhanh hơn, phải tháo trước khi rút'}</span></div>
        <div class="tq-seg"><button class:on={o.quick} onclick={() => ssdSet(id, 'quick', true)}>An toàn</button><button class:on={!o.quick} onclick={() => ssdSet(id, 'quick', false)}>Nhanh</button></div></div>
      <div class="kv"><span>Tối đa</span><b>{x.maxR} / {x.maxW} MB/s</b><span>Đã ghi</span><b>{x.written}</b><span>Đã chạy</span><b>{x.hours.toLocaleString('vi-VN')} giờ</b><span>Firmware</span><b>{x.fw}</b></div>
    </section>
  </div>
</div>

<style>
  .sp{flex:1}
  .cap{position:relative;height:10px;border-radius:5px;background:var(--s1);overflow:hidden} .cap i{display:block;height:100%;border-radius:5px} .cap s{position:absolute;top:0;bottom:0;width:2px;background:var(--t2)}
  .note{font-size:11px;color:var(--warn)}
  .n4{display:grid;grid-template-columns:repeat(4,minmax(0,1fr));gap:8px} .n4 b{font:500 15px var(--mono);color:var(--t1)} .n4 b.w{color:var(--warn)} .n4 em{font-style:normal;font-size:10px;color:var(--t3)}
  .tq-wide b{font-size:11px}
  .g2{display:grid;grid-template-columns:1fr 1fr;gap:10px;margin-top:10px;align-items:start} .gcol{display:flex;flex-direction:column;gap:10px}
  .card.cp{padding:14px 16px} h3{display:flex;align-items:center;gap:7px;font-size:13px;margin:0 0 4px!important}
  .ln{display:flex;align-items:center;gap:10px;min-height:44px;border-top:1px solid var(--line);color:var(--t2)} h3 + .ln{border-top:0}
  .ln > div:not(.tq-seg){flex:1;min-width:0} .ln b{font-size:11px;font-weight:600;color:var(--t1)} .ln div span{display:block;font-size:10px;color:var(--t3);margin-top:2px}
  .ln em{font:500 11px var(--mono);color:var(--t1);min-width:38px;text-align:right} .ln input[type=range]{width:110px;accent-color:var(--ok)}
  .ln input[type=time],.nick{background:var(--s1);border:1px solid var(--line2);border-radius:999px;color:var(--t1);font:500 11px var(--ui);padding:5px 10px;color-scheme:dark} .nick{width:130px}
  .cs{display:flex;gap:9px} .cs button{all:unset;cursor:pointer;width:16px;height:16px;border-radius:50%;background:var(--c)} .cs button.on{box-shadow:0 0 0 2px var(--s2),0 0 0 4px var(--t1)}
  .kv{display:grid;grid-template-columns:auto 1fr auto 1fr;gap:7px 12px;padding-top:10px;border-top:1px solid var(--line);font-size:11px;color:var(--t3)} .kv b{font:500 11px var(--mono);color:var(--t1)}
</style>
