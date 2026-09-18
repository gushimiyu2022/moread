use crate::{notes::NotesStore, stats::ReadingStats};
use serde_json::json;
use std::{fs, path::PathBuf};

pub fn generate(stats: &mut ReadingStats, notes: &NotesStore) -> Result<PathBuf, String> {
    stats.save();
    let payload = json!({
        "generated_at": now_text(),
        "daily_by_book": stats.daily_by_book(),
        "annotations": notes.annotations,
        "bookmarks": notes.bookmarks,
    });
    let json = serde_json::to_string(&payload)
        .map_err(|error| error.to_string())?
        .replace("</", "<\\/");
    let html = TEMPLATE.replace("__REPORT_DATA__", &json);
    let path = crate::storage::backend_file("moread-reading-report.html");
    fs::write(&path, html).map_err(|error| format!("无法写入阅读报告：{error}"))?;
    Ok(path)
}

fn now_text() -> String {
    use windows::Win32::System::SystemInformation::GetLocalTime;
    let time = unsafe { GetLocalTime() };
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}",
        time.wYear, time.wMonth, time.wDay, time.wHour, time.wMinute
    )
}

const TEMPLATE: &str = r#"<!doctype html>
<html lang="zh-CN"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>摸读 · 阅读报告</title><style>
:root{color-scheme:light;--ink:#17233b;--muted:#68758a;--line:#dfe7f1;--paper:#f7f9fc;--blue:#1677ff}
*{box-sizing:border-box}body{margin:0;background:var(--paper);color:var(--ink);font:14px/1.65 "Microsoft YaHei UI","Segoe UI",sans-serif}
main{max-width:1120px;margin:0 auto;padding:42px 28px 80px}.hero{display:flex;justify-content:space-between;align-items:end;margin-bottom:24px}
h1{margin:0;font-size:30px}.muted{color:var(--muted)}.card{background:#fff;border:1px solid var(--line);border-radius:14px;padding:22px;box-shadow:0 4px 18px #23395d0a;margin-bottom:18px}
.summary{display:flex;gap:28px;margin:12px 0 20px}.summary b{font-size:22px;display:block}.heat-wrap{overflow-x:auto;padding-bottom:6px}.calendar{display:grid;grid-template-columns:38px max-content;grid-template-rows:20px max-content;column-gap:8px}.months{position:relative;height:20px;font-size:11px;color:var(--muted)}.month{position:absolute;top:0;white-space:nowrap}.weekdays{display:grid;grid-template-rows:repeat(7,12px);gap:4px;font-size:11px;line-height:12px;color:var(--muted);text-align:right}.weekdays span:nth-child(1){grid-row:2}.weekdays span:nth-child(2){grid-row:4}.weekdays span:nth-child(3){grid-row:6}.heat{display:grid;grid-template-rows:repeat(7,12px);grid-auto-flow:column;grid-auto-columns:12px;gap:4px;width:max-content}
.day{width:12px;height:12px;border-radius:2px;background:#edf2f8}.day[data-l="1"]{background:#e8f2ff}.day[data-l="2"]{background:#d5e7ff}.day[data-l="3"]{background:#bbd8ff}.day[data-l="4"]{background:#9bc5ff}.day[data-l="5"]{background:#75adf8}.day[data-l="6"]{background:#4d93ed}.day[data-l="7"]{background:#2879df}.day[data-l="8"]{background:#1061c4}.day[data-l="9"]{background:#06499a}
.legend{display:flex;align-items:center;justify-content:end;gap:5px;margin-top:10px}.legend i{display:block;width:12px;height:12px;border-radius:2px}
.book{padding:0;overflow:hidden}.book summary{cursor:pointer;list-style:none;padding:18px 22px;display:flex;justify-content:space-between;gap:18px;align-items:center}.book summary::-webkit-details-marker{display:none}.book[open] summary{border-bottom:1px solid var(--line)}
.book-title{font-size:17px;font-weight:700}.book-body{padding:8px 22px 22px}.section-title{font-weight:700;margin:16px 0 8px}.note{border-left:3px solid #71a9f7;background:#f7faff;padding:10px 13px;margin:8px 0;border-radius:0 7px 7px 0}.note-source{color:var(--muted);font-size:12px;margin-bottom:4px}.quote{color:#33425b;font-family:"Songti SC","STSong","SimSun",serif;font-size:15px;line-height:1.75}.comment{margin-top:5px;text-decoration:underline}.bookmark{padding:7px 0;border-bottom:1px dashed var(--line)}.empty{text-align:center;padding:40px;color:var(--muted)}
@media(max-width:640px){main{padding:24px 14px}.hero{display:block}.summary{gap:16px;flex-wrap:wrap}}
</style></head><body><main><div class="hero"><div><h1>摸读 · 阅读报告</h1><div class="muted" id="generated"></div></div></div>
<section class="card"><h2>过去一年的阅读</h2><div class="summary"><div><b id="days">0</b><span class="muted">阅读天数</span></div><div><b id="total">0 分钟</b><span class="muted">累计时长</span></div><div><b id="books">0</b><span class="muted">阅读书籍</span></div></div><div class="heat-wrap"><div class="calendar"><div></div><div class="months" id="months"></div><div class="weekdays"><span>周一</span><span>周三</span><span>周五</span></div><div class="heat" id="heat"></div></div></div><div class="legend"><span class="muted">5 分钟以内</span><i style="background:#e8f2ff"></i><i style="background:#bbd8ff"></i><i style="background:#75adf8"></i><i style="background:#2879df"></i><i style="background:#06499a"></i><span class="muted">4 小时以上</span></div></section>
<div id="book-list"></div></main><script>const DATA=__REPORT_DATA__;
const esc=s=>String(s??'').replace(/[&<>"']/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));
const fmt=s=>{s=Number(s)||0;const h=Math.floor(s/3600),m=Math.floor(s%3600/60);return h?`${h} 小时 ${m} 分钟`:`${m} 分钟`};
const name=p=>{p=String(p||'');const n=p.split(/[\\/]/).pop().replace(/\.(epub|txt)$/i,'');return n||'未命名书籍'};
document.getElementById('generated').textContent=`生成于 ${DATA.generated_at}`;
const totals={},days=DATA.daily_by_book||{};for(const [d,bs] of Object.entries(days))for(const [b,s] of Object.entries(bs)){totals[b]=(totals[b]||0)+Number(s)}
const now=new Date(),end=new Date(now.getFullYear(),now.getMonth(),now.getDate()),start=new Date(end);start.setDate(end.getDate()-364-start.getDay());
const heat=document.getElementById('heat');let readDays=0,yearSeconds=0,max=0,series=[];
for(let d=new Date(start);d<=end;d.setDate(d.getDate()+1)){const key=[d.getFullYear(),String(d.getMonth()+1).padStart(2,'0'),String(d.getDate()).padStart(2,'0')].join('-');const sec=Object.values(days[key]||{}).reduce((a,b)=>a+Number(b),0);if(d>=new Date(end.getFullYear(),end.getMonth(),end.getDate()-364)){if(sec)readDays++;yearSeconds+=sec;max=Math.max(max,sec)}series.push([key,sec,d.getMonth()+1])}
for(const [key,sec] of series){const e=document.createElement('span');e.className='day';e.dataset.l=sec===0?0:sec<=300?1:Math.min(9,2+Math.floor((sec-1)/1800));e.title=`${key} · ${fmt(sec)}`;heat.appendChild(e)}
const months=document.getElementById('months');months.style.width=`${Math.ceil(series.length/7)*16-4}px`;let previous=0,lastColumn=-4;series.forEach((item,index)=>{const month=item[2],column=Math.floor(index/7);if(month!==previous&&column-lastColumn>=3){const label=document.createElement('span');label.className='month';label.style.left=`${column*16}px`;label.textContent=`${month}月`;months.appendChild(label);lastColumn=column}previous=month});
document.getElementById('days').textContent=readDays;document.getElementById('total').textContent=fmt(yearSeconds);document.getElementById('books').textContent=Object.keys(totals).length;
const groups={};const get=(key,title)=>groups[key]??=( {key,title:title||name(key),seconds:totals[key]||0,annotations:[],bookmarks:[]} );
for(const [key,seconds] of Object.entries(totals))get(key,name(key)).seconds=seconds;
for(const a of DATA.annotations||[])get(a.book,a.book_title||name(a.book)).annotations.push(a);
for(const b of DATA.bookmarks||[])get(b.book,b.book_title||name(b.book)).bookmarks.push(b);
const list=document.getElementById('book-list'),ordered=Object.values(groups).sort((a,b)=>b.seconds-a.seconds);
if(!ordered.length)list.innerHTML='<div class="card empty">还没有可生成报告的阅读记录</div>';
for(const b of ordered){const el=document.createElement('details');el.className='card book';const notes=b.annotations.map(a=>`<div class="note"><div class="note-source">来源章节：${esc(a.chapter||'未记录')}</div><div class="quote">“${esc(a.text)}”</div><div class="comment">${esc(a.note)}</div></div>`).join('')||'<div class="muted">暂无批注</div>';const marks=b.bookmarks.map(m=>`<div class="bookmark">${esc(m.label)}</div>`).join('')||'<div class="muted">暂无书签</div>';el.innerHTML=`<summary><span class="book-title">${esc(b.title)}</span><span>${fmt(b.seconds)} · ${b.annotations.length} 条批注 · ${b.bookmarks.length} 个书签</span></summary><div class="book-body"><div class="section-title">批注</div>${notes}<div class="section-title">书签</div>${marks}</div>`;list.appendChild(el)}
</script></body></html>"#;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::notes::{Annotation, NotesStore};

    #[test]
    fn generated_report_contains_heatmap_and_chinese_notes() {
        let mut stats = ReadingStats::load();
        stats.add_second("report-test.epub");
        let mut notes = NotesStore::default();
        notes.annotations.push(Annotation {
            book: "report-test.epub".into(),
            book_title: "报告测试书".into(),
            text: "选中的原文".into(),
            note: "这里是批注".into(),
            chapter: "第一章".into(),
            ..Default::default()
        });
        let path = generate(&mut stats, &notes).expect("report should be generated");
        let html = fs::read_to_string(path).expect("report should be readable");
        assert!(html.contains("过去一年的阅读"));
        assert!(html.contains("周一"));
        assert!(html.contains("4 小时以上"));
        assert!(html.contains("报告测试书"));
        assert!(html.contains("这里是批注"));
        assert!(html.contains("来源章节"));
        assert!(html.contains("第一章"));
        assert!(html.contains(".quote{color:#33425b;font-family:"));
        assert!(html.contains("text-decoration:underline"));
    }
}
