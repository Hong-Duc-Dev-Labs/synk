<script lang="ts">
  // Các trang lấy theo Mạc Họa Kỳ Studio: Khám phá · Phím tắt · Ủng hộ · nhóm làm app.
  import { LINK, VIDEO, TOPICS, TEAM, SCCTLM_LOGO, openWeb, plain } from './family';
  let { page, say, go }: { page: 'explore' | 'keys' | 'give' | 'team'; say: (m: string) => void; go: (p: string) => void } = $props();
  let q = $state(''), topic = $state('');
  const list = $derived(VIDEO.filter(v => (!topic || v.g.includes(topic)) && plain(v.n + ' ' + v.t).includes(plain(q.replace(/#/g, ' ').trim()))));
  const copy = (no: string) => { const n = no.replace(/\D/g, ''); navigator.clipboard.writeText(n).then(() => say(`Đã chép số tài khoản ${n}`), () => say(`Không chép được. Số tài khoản: ${n}`)); };
  const KEYS: [string, [string, string][]][] = [
    ['Dùng ở mọi nơi', [['Mở Trang chủ', 'Win+Shift+E'], ['Chụp màn hình', 'PrtSc'], ['Chụp màn hình (cách 2)', 'Win+Shift+S'], ['Quay màn hình', 'Win+Shift+R'], ['Hút màu', 'Win+Shift+C']]],
    ['Khi đang chụp', [['Chọn chữ', 'V'], ['Mũi tên', 'A'], ['Khung', 'R'], ['Elip', 'E'], ['Bút', 'P'], ['Bút dạ quang', 'H'], ['Thêm chữ', 'T'], ['Đánh số', 'N'], ['Làm mờ', 'B'], ['Chụp cả màn', 'F'], ['Chọn hết chữ', 'Ctrl+A'], ['Chép chữ đang chọn', 'Ctrl+C'], ['Hoàn tác', 'Ctrl+Z'], ['Làm lại', 'Ctrl+Y'], ['Copy ảnh', 'Enter'], ['Thoát', 'Esc']]],
  ];
</script>
{#if page === 'explore'}
  <section class="card cp-set"><h3>Mới từ cộng đồng</h3>
    <div class="ch"><img src={SCCTLM_LOGO} alt="" /><div><b>Group SCCTLM</b><small>Tin cộng đồng</small></div><button class="p" onclick={() => openWeb(LINK.fb)}>Xem trên Facebook</button></div></section>
  <section class="card cp-set"><h3>Học cùng SCCTLM</h3>
    <div class="ch"><img src={SCCTLM_LOGO} alt="" /><div><b>SCCTLM</b><small>@scctlm · {VIDEO.length} bài miễn phí</small></div><button class="p" onclick={() => openWeb(LINK.ch)}>Xem kênh</button><button class="p" onclick={() => openWeb(LINK.pl)}>Mở playlist</button></div>
    <div class="fl"><input placeholder="Tìm bài hướng dẫn" bind:value={q} aria-label="Tìm bài hướng dẫn" /><div class="seg">{#each TOPICS as [k, n]}<button class:on={topic === k} onclick={() => (topic = k)}>{n}</button>{/each}</div></div>
    <div class="vs">{#each list as v (v.id)}<button class="v" onclick={() => openWeb(`https://youtu.be/${v.id}`)} title="{v.t}. Xem trên YouTube"><span><img loading="lazy" alt="" src="https://i.ytimg.com/vi/{v.id}/mqdefault.jpg" onerror={e => (e.currentTarget as HTMLElement).remove()} /><svg viewBox="0 0 24 24"><path d="M8 5.500l11 6.500-11 6.500z" /></svg></span><b>{v.n} {v.t}</b></button>{/each}</div>
    {#if !list.length}<p class="hint">{q ? `Không thấy bài nào khớp “${q}”.` : 'Chưa có bài nào ở chủ đề này.'}</p>{/if}</section>
{:else if page === 'keys'}
  {#each KEYS as [t, rows]}<section class="card cp-set"><h3>{t}</h3><div class="ks">{#each rows as [n, k]}<div><span>{n}</span><i>{#each k.split('+') as x}<kbd>{x}</kbd>{/each}</i></div>{/each}</div></section>{/each}
{:else if page === 'give'}
  <div class="gv">{#each TEAM as g}<section class="card cp-set"><div class="ch"><img class="av" src={g.a} alt="" /><div><b>Ủng hộ {g.n}</b><small>{g.r}</small></div></div>
    <img class="qr" src={g.qr} alt="Mã QR ủng hộ {g.n}, {g.bank} {g.no}" /><dl><dt>Chủ tài khoản</dt><dd>{g.own}</dd><dt>Ngân hàng</dt><dd>{g.bank}</dd><dt>Số tài khoản</dt><dd>{g.no}</dd></dl><button class="p go" onclick={() => copy(g.no)}>Chép số tài khoản</button></section>{/each}</div>
{:else}
  <section class="card cp-set"><h3>Đội ngũ phát triển</h3>{#each TEAM as t}<button class="ch lk" onclick={() => openWeb(t.u)}><img class="av" src={t.a} alt="" /><div><b>{t.n}</b><small>{t.r}</small></div><span>↗</span></button>{/each}</section>
  <section class="card cp-set"><h3>Liên hệ</h3>{#each [['Group Facebook SCCTLM', LINK.fb], ['YouTube @scctlm', LINK.ch], ['Báo lỗi trên GitHub', LINK.bug]] as [n, u]}<button class="ln" onclick={() => openWeb(u)}>{n}<span>↗</span></button>{/each}
    <button class="ln" onclick={() => go('give')}>Ủng hộ nhóm làm app<span>›</span></button></section>
  <section class="card cp-set"><h3>Về SCCTLM</h3><p>SCCTLM là viết tắt của Sáng chơi chữ, Tối làm màu: cộng đồng chia sẻ typography, Photoshop và Illustrator cho người Việt. Các công cụ ở đây làm ra từ chính việc thiết kế hằng ngày.</p></section>
  <section class="card cp-set"><h3>Riêng tư và bản quyền</h3><p>S.ynk chạy trên máy bạn. Ảnh chụp chỉ được gửi lên Google khi bạn bấm Copy chữ, Dịch hoặc Tìm ảnh. Kiểm tra bản mới chỉ hỏi GitHub, không gửi thông tin máy.</p></section>
{/if}
<style>
  section{padding:14px 16px;flex:none} h3{font-size:13px;margin:0 0 8px!important} p{margin:0;font-size:11px;line-height:1.6;color:var(--t2)}
  .ch{display:flex;align-items:center;gap:12px;padding:6px 0} .ch img{width:40px;height:40px;border-radius:12px;object-fit:cover} .ch .av{border-radius:50%} .ch div{flex:1;min-width:0} .ch b{display:block;font-size:13px;color:var(--t1)} .ch small{font-size:11px;color:var(--t3)}
  .lk,.ln{all:unset;box-sizing:border-box;cursor:pointer;width:100%;display:flex;align-items:center;gap:12px;padding:8px;border-radius:12px;color:var(--t1)} .lk:hover,.ln:hover{background:var(--s3)} .ln{font-size:11px;justify-content:space-between;min-height:36px} .lk span,.ln span{color:var(--t3)}
  .p{all:unset;box-sizing:border-box;cursor:pointer;height:28px;line-height:28px;padding:0 14px;border-radius:999px;background:var(--s3);font-size:11px;font-weight:600;color:var(--t1);white-space:nowrap} .p:hover{background:var(--line2)} .p.go{background:#32c879;color:#06140c;width:100%;text-align:center;height:32px;line-height:32px} .p.go:hover{background:#44d98a}
  .fl{display:flex;gap:10px;margin:10px 0;align-items:center} .fl input{flex:1;min-width:0;height:30px;padding:0 14px;border-radius:999px;border:1px solid var(--line2);background:var(--s1);color:var(--t1);font:400 11px var(--ui)}
  .vs{display:grid;grid-template-columns:repeat(3,minmax(0,1fr));gap:12px} .v{all:unset;cursor:pointer;min-width:0} .v span{position:relative;display:grid;place-items:center;aspect-ratio:16/9;border-radius:12px;overflow:hidden;background:var(--s3)} .v img{position:absolute;inset:0;width:100%;height:100%;object-fit:cover} .v svg{position:relative;width:30px;fill:#fff;opacity:0;filter:drop-shadow(0 1px 4px #000);transition:opacity .15s} .v:hover svg,.v:focus-visible svg{opacity:1} .v b{display:block;margin-top:6px;font-size:11px;font-weight:600;line-height:1.4;color:var(--t1)}
  .hint{padding:14px 0} .ks{display:grid;grid-template-columns:1fr 1fr;gap:0 24px} .ks div{display:flex;align-items:center;justify-content:space-between;min-height:34px;border-top:1px solid var(--line);font-size:11px;color:var(--t2)} .ks div:nth-child(-n+2){border-top:0} .ks i{display:flex;gap:4px;font-style:normal}
  .gv{display:grid;grid-template-columns:1fr 1fr;gap:10px} .qr{width:100%;max-width:230px;margin:8px auto;display:block;border-radius:12px} dl{display:grid;grid-template-columns:auto 1fr;gap:6px 14px;font-size:11px;margin:8px 0 12px} dt{color:var(--t3)} dd{margin:0;text-align:right;color:var(--t1);font-weight:600}
</style>
