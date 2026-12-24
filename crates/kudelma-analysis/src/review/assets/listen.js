// The only media sources are embedded WAVs. Labels always enter the DOM as text.
"use strict";
const byId = id => document.getElementById(id);
const {run, cases} = JSON.parse(byId("data").textContent);
const palette = ["#00736b", "#984200", "#5641b6", "#9d2252", "#2f5c99", "#5a6516"];
const node = (tag, text) => {
    const n = document.createElement(tag);
    if (text !== undefined) n.textContent = text;
    return n;
};
const track = (tag, i, name) => {
    const n = node(tag, name);
    n.className = "track";
    n.style.setProperty("--ink", palette[i]);
    return n;
};
const fmt = x => Number.isFinite(x) ? x.toFixed(2) : "–";
let item, active, selected, queue, masked, from, until, position, cueTimer;
const statusLine = byId("status");
const slider = byId("progress");

function table(id, headings, values, bars = false) {
    const table = node("table");
    const head = table.createTHead().insertRow();
    for (const h of ["Track", ...headings]) head.append(node("th", h));
    const max = Math.max(15, ...values.flat().filter(Number.isFinite));
    const body = table.createTBody();
    values.forEach((v, i) => {
        const row = body.insertRow();
        row.append(track("th", i, item.tracks[i].label));
        for (const x of v) {
            const cell = row.insertCell();
            cell.textContent = fmt(x);
            if (bars && Number.isFinite(x)) {
                const bar = node("div");
                bar.className = "bar";
                const fill = node("div");
                fill.style.setProperty("--ink", palette[i]);
                fill.style.width = 100*x/max+"%";
                bar.append(fill);
                cell.append(bar);
            }
        }
    });
    byId(id).replaceChildren(table);
    return max;
}

function plot(key, caption) {
    const series = item.tracks.map(t => t[key]);
    if (!series.some(s => s?.length)) return;
    const width = Math.max(...series.map(s => s.length));
    const extent = key === "level_db" ? width/100 : 12;
    const canvas = node("canvas");
    canvas.width = 920;
    canvas.height = 402;
    canvas.setAttribute("aria-label", caption + ". Values in report.json");
    canvas.setAttribute("role", "img");
    const g = canvas.getContext("2d");
    g.font = "24px system-ui";
    g.fillStyle = "#42514c";
    for (let k=0; k<=4; k++) {
        const y = 30 + 79*k;
        g.fillText(String(-20*k), 0, y+7);
        g.fillText(String(+(extent*k/4).toFixed(2)), 51+198*k, 386);
        g.fillRect(60,y,810,1);
    }
    series.forEach((s,i) => {
        g.strokeStyle = palette[i];
        g.lineWidth = 3;
        g.setLineDash(i ? [6*i,5] : []);
        g.beginPath();
        s.forEach((v,k) => g.lineTo(60+810*k/width, 30-3.95*Math.min(0,Math.max(-80,v))));
        g.stroke();
    });
    const panel = node("div");
    panel.append(node("h3",caption),canvas);
    byId("plots").append(panel);
}

// One column per measured interval. Missing windows break the line.
// All measurements and window boundaries come from the Rust report.
function bandPlot(values, labels, key, band) {
    const canvas = node("canvas");
    canvas.width = 1420;
    canvas.height = 330;
    canvas.setAttribute("role","img");
    canvas.setAttribute("aria-label", "Selected band over time. Values in the following table.");
    const g = canvas.getContext("2d");
    const [low, high] = key === "level_db" ? [-80,20] :
        key.endsWith("_percent") ? [0,100] :
        key === "above_median_db" ? [0,140] : [band.low_hz,band.high_hz];
    const x = k => 115 + (k+0.5)*1290/labels.length;
    const y = v => 260-230*(v-low)/(high-low);
    g.font = "22px system-ui";
    g.fillStyle = "#42514c";
    g.textAlign="right";
    for (let k=0; k<=4; k++) {
        const v=low+(high-low)*k/4;
        g.fillText(String(Math.round(v)), 100, y(v)+7);
        g.fillRect(115,y(v),1290,1);
    }
    g.textAlign="center";
    labels.forEach((s,k)=>g.fillText(s,x(k),306));
    values.forEach((row,i)=>{
        g.fillStyle=g.strokeStyle=palette[i];
        g.lineWidth=4;
        g.setLineDash(i ? [6*i,5] : []);
        g.beginPath();
        row.forEach((v,k)=>{
            if (!Number.isFinite(v)) return;
            const px=x(k), py=y(Math.max(low,Math.min(v,high)));
            if (Number.isFinite(row[k-1])) g.lineTo(px,py);
            else g.moveTo(px,py);
            g.fillRect(px-5,py-5,10,10);
        });
        g.stroke();
    });
    byId("bandPlot").replaceChildren(canvas);
}

function showBand() {
    const tracks = item.tracks.map(t=>t.envelope);
    const index = byId("band").selectedIndex;
    const key = byId("measure").value;
    const bands = tracks.map(e=>e?.bands[index]);
    const windows = tracks.map(e=>e?.windows.filter(w=>w.part==="fixed") || []);
    const longest = windows.reduce((a,b)=>a.length>b.length ? a:b);
    const labels = longest.map(w=>w.from_ms+"–"+w.to_ms);
    const values = windows.map(row=>labels.map((_,k)=>row[k]?.readings[index]?.[key]));
    byId("bandNote").textContent = "Columns show intervals in ms. Each has the same width on the page. " +
        (key==="level_db" ? "The chart spans −80 to +20 dB." :
        key==="share_percent" ? "This band's share of all power in the same window. Check Level to see how loud that window is." :
        key==="spread_percent" ? "The effective share of bins carrying the power in this band. A few strong tones give a small share. Compare tracks in the same interval." :
        "Each peak is the strongest bin. A large gap above the median can indicate an isolated tone. Compare tracks in the same interval. Longer windows resolve more peaks.");
    bandPlot(values, labels, key, bands.find(Boolean));
    table("bandTable",labels,values);
    table("bandTimes",["Window ms","Peak ms","Fall 10 dB · ms","Fall 20 dB · ms"],
        bands.map(b=>[b?.width_ms,b?.peak_ms,b?.fall_10_ms,b?.fall_20_ms]));
    table("parts",["Attack dB","Body starts ms","Body dB","Tail starts ms","Tail dB"],
        tracks.map(e=>{
            const part = name => e?.windows.find(w=>w.part===name);
            const level = name => part(name)?.readings[index]?.level_db;
            return [level("attack"),part("body")?.from_ms,level("body"),part("tail")?.from_ms,level("tail")];
        }));
}

function envelopes() {
    const e = item.tracks.find(t=>t.envelope)?.envelope;
    byId("envelopes").hidden=!e;
    if (!e) return;
    const select=byId("band");
    const previous=select.selectedIndex;
    select.replaceChildren(...e.bands.map(b=>{
        const m=b.multiples;
        if (!m) return new Option(b.low_hz+"–"+b.high_hz+" Hz");
        const range=m.first===m.last ? m.first : m.first+"–"+m.last;
        return new Option(range+" × note ("+b.low_hz.toFixed(1)+"–"+b.high_hz.toFixed(1)+" Hz)");
    }));
    select.selectedIndex=previous<0 || previous>=e.bands.length ? 5 : previous;
    select.onchange=byId("measure").onchange=showBand;
    showBand();
}

// Select a pair without recomputing measurements in the player. The
// report keeps each pair once, in track order. Reverse every sign together.
function levelPair() {
    const data=item.curves;
    const a=Number(byId("first").value), b=Number(byId("second").value);
    const pair=data?.pairs.find(p=>p.first===Math.min(a,b) && p.second===Math.max(a,b));
    if (!pair) return;
    const d=pair.delta;
    const names=["Whole","Earlier","Later"];
    const regions=d.stretches.map((s,i)=>[names[i],s]);
    if(d.near_peak) regions.push(["Near peak",d.near_peak]);
    if(d.fade) regions.push(["Fade",d.fade]);
    return {data, a, b, x:data.tracks[a], y:data.tracks[b], d, regions, sign:a<b?1:-1};
}

// Each row can have its own label, including the signed difference.
function readings(id, columns, rows) {
    const grid=node("table"), head=grid.createTHead().insertRow();
    for (const name of ["Track", ...columns]) head.append(node("th",name));
    const body=grid.createTBody();
    for (const [label, ...cells] of rows) {
        const row=body.insertRow();
        row.append(label);
        for (const value of cells) row.insertCell().textContent=value ?? "–";
    }
    byId(id).replaceChildren(grid);
}

function showCurves() {
    const p=levelPair();
    byId("curves").hidden=!p;
    if (!p) return;
    chooseBand(p);
    const {a,b,x,y,d,sign,data}=p;
    const name=i=>track("span",i,item.tracks[i].label);
    byId("which").replaceChildren(name(a)," minus ",name(b),". Above zero, the first is louder. Change the pair with Compare.");
    const label=i=>track("th",i,item.tracks[i].label);
    const times=c=>[c.peak_ms,...c.fall_ms];
    readings("falls",["Peak",...data.fall_db.map(n=>"−"+n+" dB")],[
        [label(a),...times(x)], [label(b),...times(y)],
        [node("th","Difference"),...times(d).map(n=>n==null?null:sign*n)]]);
    const region=byId("region");
    region.replaceChildren(...p.regions.map(([title,s],k)=>new Option(
        title+" · "+s.from_ms+"–"+s.to_ms+" ms",String(k))));
    region.disabled=!p.regions.length;
    const slider=byId("moment");
    slider.min="0";
    slider.max=String(Math.max(0,Math.max(x.short_dbfs.length,y.short_dbfs.length)-1));
    slider.value=String(Math.min(Number(slider.max),Math.round(100/data.step_ms)));
    region.onchange=()=>{
        const s=p.regions[region.selectedIndex]?.[1];
        if (!s) {
            byId("rhythm").textContent="No continuous overlap to measure.";
        } else {
            const row=(n,m)=>[n,fmt(m.span_db),fmt(m.ripple_db),...Array.from({length:3},(_,k)=>{
                const w=m.waves[k];
                return w ? fmt(w.hz)+" Hz · "+fmt(w.depth_db)+" dB · "+fmt(w.cycles)+" cycles · "+fmt(w.percent)+"%" : null;
            })];
            readings("rhythm",["Span dB","Ripple dB","Strongest wave","Second","Third"],[
                row(label(a),sign>0?s.first:s.second),row(label(b),sign>0?s.second:s.first),
                row(node("th","Difference"),s.difference)]);
        }
        drawCurves(p);
    };
    slider.oninput=byId("alignment").onchange=byId("span").onchange=byId("trend").onchange=()=>drawCurves(p);
    region.onchange();
}

// Only presentation happens here. Both panels use the same time and
// leave a gap where either the measurement or a full window is absent.
function drawCurves(p) {
    const {a,b,x,y,d,sign,data}=p;
    const c=byId("curvetrace"), g=c.getContext("2d");
    const cursor=byId("moment");
    const step=data.step_ms, offset=data.centre_ms/step;
    const last=Math.max(0,Math.max(x.short_dbfs.length,y.short_dbfs.length)-1);
    const section=p.regions[byId("region").selectedIndex]?.[1];
    let lo=0, hi=last;
    const span=byId("span").value;
    const view=span==="region"?section:span==="late"?d.stretches[2]:span==="overlap"?d.stretches[0]:null;
    if (span==="start") hi=Math.min(last,250/step);
    if (view) {lo=view.from_ms/step; hi=view.to_ms/step;}
    const k=Math.max(lo,Math.min(hi,Number(cursor.value)));
    cursor.min=String(lo); cursor.max=String(hi); cursor.value=String(k);
    if (span==="zoom") {lo=Math.max(0,k-250/step); hi=Math.min(last,k+250/step);}
    hi=Math.max(lo+1,hi);
    bandChart(p,lo*step,hi*step,k*step);
    const raw=byId("alignment").value==="raw", unit=raw?" dBFS":" dB";
    const delta=raw?d.raw_db:d.shape_db;
    const get=(t,i)=>{
        const value=t.smooth_dbfs[i-offset];
        return value==null?null:value-(raw?0:(t.peak_dbfs??0));
    };
    const gap=i=>delta[i-offset]==null?null:sign*delta[i-offset];
    const format=v=>v==null?"–":fmt(v)+unit;
    byId("readout").textContent=k*step+" ms · "+format(get(x,k))+" / "+format(get(y,k))+
        " · Difference "+fmt(gap(k))+" dB · 5 ms RMS "+fmt(x.short_dbfs[k])+" / "+fmt(y.short_dbfs[k])+" dBFS";
    cursor.setAttribute("aria-valuetext",byId("readout").textContent);
    const left=96, width=c.width-left-36;
    const time=i=>left+width*(i-lo)/(hi-lo);
    c.onclick=e=>{
        const display=c.getBoundingClientRect();
        const fraction=((e.clientX-display.left)*c.width/display.width-left)/width;
        cursor.value=String(Math.round(lo+Math.min(1,Math.max(0,fraction))*(hi-lo)));
        drawCurves(p);
    };
    g.clearRect(0,0,c.width,c.height);
    g.font="19px system-ui";
    let high=-Infinity, low=Infinity, diff=1;
    for (let i=lo; i<=hi; i++) {
        for (const n of [get(x,i),get(y,i)]) if (n!=null && n> -139.99) {
            high=Math.max(high,n); low=Math.min(low,n);
        }
        diff=Math.max(diff,Math.abs(gap(i)??0));
    }
    if (!Number.isFinite(high)) {high=0; low=-60;}
    high=Math.ceil(high)+1;
    low=Math.max(high-64,Math.min(high-6,Math.floor(low)-1));
    diff=Math.ceil(diff*2)/2;
    const axis=(top,height,max,min,caption)=>{
        g.fillStyle="#223a35";
        g.textAlign="left";
        g.fillText(caption,left,top-13);
        const yy=v=>top+height*(max-v)/(max-min);
        g.textAlign="right";
        for(let j=0;j<=4;j++) {
            const v=max+(min-max)*j/4;
            g.fillStyle="#455850";
            g.fillText(String(+v.toFixed(2)),left-13,yy(v)+6);
            g.fillStyle=v===0?"#879b97":"#dce4e1";
            g.fillRect(left,yy(v),width,1);
        }
        return yy;
    };
    const level=axis(40,203,high,low,raw?"RMS · dBFS":"Level from each peak · dB");
    const error=axis(298,185,diff,-diff,"First minus second · dB");
    g.fillStyle="#435852";
    for(let j=0;j<=4;j++) {
        const i=lo+(hi-lo)*j/4;
        g.textAlign=j===0?"left":j===4?"right":"center";
        g.fillText(String(Math.round(i*step))+" ms",time(i),522);
    }
    const plot=(top,height,fn,scale,colour,dash,weight)=>{
        g.save();
        g.beginPath(); g.rect(left,top,width,height); g.clip();
        g.lineWidth=weight; g.strokeStyle=colour; g.setLineDash(dash); g.beginPath();
        let start=true;
        for(let i=lo;i<=hi;i++) {
            const v=fn(i);
            if(!Number.isFinite(v)) {start=true; continue;}
            if(start) g.moveTo(time(i),scale(v)); else g.lineTo(time(i),scale(v));
            start=false;
        }
        g.stroke(); g.restore();
    };
    plot(40,203,i=>get(x,i),level,palette[a],[],3.5);
    plot(40,203,i=>get(y,i),level,palette[b],[9,4],3);
    plot(298,185,gap,error,"#513a95",[],3);
    if(byId("trend").checked && section) {
        const bend=(m,base)=>i=>{
            const t=2*(i*step-section.from_ms)/(section.to_ms-section.from_ms)-1;
            const [p,q,r]=m.trend_db;
            return Math.abs(t)>1?null:p+q*t+r*t*t-base;
        };
        for(const [t,i,m] of [[x,a,sign>0?section.first:section.second],[y,b,sign>0?section.second:section.first]]) {
            plot(40,203,bend(m,raw?0:t.peak_dbfs),level,palette[i],[2,5],2.5);
        }
        const change=bend(section.difference,0);
        const gain=raw?x.peak_dbfs-y.peak_dbfs:0;
        plot(298,185,i=>{
            const value=change(i);
            return value==null?null:sign*value+gain;
        },error,"#513a95",[2,5],2.5);
    }
    if (k>=lo && k<=hi) {g.fillStyle="#52685d"; g.fillRect(time(k),40,1.5,443);}
}

// Reading times use the clock of the selected frequency band. An
// individual high-band step can fall between two whole-note readings.
function bandName(b) {
    const m=b.multiples;
    if (!m) return [b.low_hz,b.high_hz].map(f=>Number(f.toFixed(2))).join("–")+" Hz";
    return (m.first===m.last?m.first:m.first+"–"+m.last)+" × note";
}

function chooseBand(p) {
    const rows=p.data.bands?.[p.a];
    byId("bandchange").hidden=!rows?.length;
    if (!rows?.length) return;
    const select=byId("pathband"), previous=select.selectedIndex;
    select.replaceChildren(...rows.map((b,i)=>new Option(bandName(b),String(i))));
    select.selectedIndex=previous>=0 && previous<rows.length ? previous : 0;
    byId("maplabels").replaceChildren(
        track("span",p.a,item.tracks[p.a].label)," stronger above zero · ",
        track("span",p.b,item.tracks[p.b].label)," stronger below zero.");
}

// Use the full window power for colour. Subtract the same whole-note
// peak from every band of a track for shape, preserving relative levels.
function bandChart(p,start,end,ms) {
    if (byId("bandchange").hidden) return;
    const {a,b,data,x,y}=p;
    const first=data.bands[a],second=data.bands[b];
    const select=byId("pathband"), index=select.selectedIndex;
    const band=first[index],step=band.width_ms/4;
    const cursor=byId("bandat"),units=byId("bandunits"),mode=units.value;
    const n=Math.max(band.points.length,second[index].points.length);
    const lo=Math.max(0,Math.ceil(start/step)-2),hi=Math.min(n-1,Math.floor(end/step)-2);
    const k=Math.max(lo,Math.min(hi,Math.round(ms/step)-2));
    cursor.min=String(lo);cursor.max=String(Math.max(lo,hi));
    cursor.value=String(k);cursor.disabled=hi<lo;
    const at=hi<lo?ms:(k+2)*step;
    const read=(point,peak)=>{
        if (!point) return null;
        return mode==="share"?point[1]:mode==="level"?point[0]:point[0]-peak;
    };
    const pair=(i,j)=>[read(first[i].points[j],x.peak_dbfs),read(second[i].points[j],y.peak_dbfs)];
    const difference=([v,w])=>v==null||w==null?null:v-w;
    const now=pair(index,k),gap=difference(now);
    const unit=mode==="level"?" dBFS":" dB";
    const line=bandName(band)+" · "+step*4+" ms window · "+(hi<lo?"No complete window here":
        at+" ms · "+fmt(now[0])+unit+" / "+fmt(now[1])+unit+" · Difference "+(gap>0?"+":"")+fmt(gap)+" dB");
    byId("bandpoint").textContent=line;
    cursor.setAttribute("aria-valuetext",line);

    const c=byId("bandmotion"),g=c.getContext("2d");
    const small=(c.clientWidth||850)<550;
    const L=small?187:210,T=12,R=(c.width=small?810:1200)-35;
    const h=small?40:32,N=first.length,D=T+h*N+25,H=c.height=D+245;
    const X=t=>L+(R-L)*(t-start)/(end-start);
    g.font=(small?"20":"19")+"px system-ui";g.textBaseline="middle";
    g.textAlign="right";
    for (let i=0;i<N;i++) {
        const one=first[i],two=second[i],dt=one.width_ms/4;
        const top=T+i*h;
        g.fillStyle=i===index?"#143f33":"#55665d";
        g.fillText(bandName(one),L-14,top+h/2);
        g.fillStyle="#edf1ef";g.fillRect(L,top+1,R-L,h-2);
        const limit=Math.min(Math.max(one.points.length,two.points.length),Math.floor(end/dt)-1);
        for (let j=Math.max(0,Math.ceil(start/dt)-2);j<limit;j++) {
            const values=pair(i,j),delta=difference(values);
            if (values.every(v=>v==null)) continue;
            const startX=X(Math.max(start,(j+1.5)*dt));
            const width=X(Math.min(end,(j+2.5)*dt))-startX;
            if (delta==null) {
                const onlyFirst=values[0]!=null;
                g.fillStyle=palette[onlyFirst?a:b];
                g.fillRect(startX,top+h*(onlyFirst?0.16:0.71),width+.3,h*.13);
            } else {
                g.globalAlpha=Math.min(1,Math.abs(delta)/12);
                g.fillStyle=palette[delta>=0?a:b];g.fillRect(startX,top+1,width+.25,h-2);
                g.globalAlpha=1;
            }
        }
        if (i===index) {
            g.fillStyle="#223f34";g.fillRect(L,top,R-L,2);g.fillRect(L,top+h-2,R-L,2);
        }
    }

    let low=Infinity,high=-Infinity;
    for (let j=lo;j<=hi;j++) for (const v of pair(index,j)) {
        if (v!=null) {low=Math.min(low,v);high=Math.max(high,v);}
    }
    if (!Number.isFinite(low)) {low=-60;high=0;}
    const mid=(low+high)/2,span=Math.max(6,high-low+2);
    const Y=v=>D+94+(mid-v)*184/span;
    for (let i=-1;i<=1;i++) {
        const v=mid+i*span/2;
        g.fillStyle="#d6ded9";g.fillRect(L,Y(v),R-L,1);
        g.fillStyle="#42594d";g.fillText(fmt(v)+unit,L-14,Y(v));
    }
    for (const [t,ink] of [[0,palette[a]],[1,palette[b]]]) {
        let open=false;g.beginPath();g.strokeStyle=ink;g.lineWidth=2.6;
        for (let j=lo;j<=hi;j++) {
            const v=pair(index,j)[t];
            if (v==null) {open=false;continue;}
            const px=X((j+2)*step);
            if (open) g.lineTo(px,Y(v)); else g.moveTo(px,Y(v));
            open=true;
        }
        g.stroke();
    }
    g.fillStyle="#2e4038";g.fillRect(X(at),T,1.5,D+188-T);
    for(let i=0;i<=4;i++) {
        const time=start+i*(end-start)/4;
        g.textAlign=i===0?"left":i===4?"right":"center";
        g.fillText(Math.round(time)+" ms",X(time),H-22);
    }
    const show=t=>bandChart(p,start,end,t);
    cursor.oninput=()=>show((Number(cursor.value)+2)*step);
    units.onchange=select.onchange=()=>show(at);
    c.onclick=e=>{
        const box=c.getBoundingClientRect();
        const i=Math.floor(((e.clientY-box.top)*H/box.height-T)/h);
        if (i>=0 && i<N) select.selectedIndex=i;
        const f=((e.clientX-box.left)*c.width/box.width-L)/(R-L);
        show(f<0?at:start+Math.min(1,f)*(end-start));
    };
}

function showCharts() {
    showCurves();
    envelopes();
    byId("movement").hidden = !item.hz;
    if (item.hz) {
        const max = table("motion",["Level","H2","H3","H4","H5","H6"],
            item.tracks.map(t => t.motion.span_db || Array(6).fill(null)), true);
        byId("reasons").textContent = ["Bars span 0 to "+fmt(max)+" dB.",
            ...item.tracks.filter(t => t.motion.reason).map(t => t.label+" · "+t.motion.reason)].join(" ");
    }
    byId("plots").replaceChildren();
    plot("level_db","10 ms RMS · dBFS vs seconds");
    plot("attack","Attack · peak dB vs kHz");
    plot("body","Body · peak dB vs kHz");
    table("levels",["Peak","RMS dBFS","Onset ms","Gain dB","Gap dB"],
        item.tracks.map(t => [t.peak,t.rms_dbfs,t.onset/48,t.gain_db,t.source.gap?.mean]));
    table("texture",["Attack ms","Bright attack Hz","Bright body Hz","Noise attack dB","Noise body dB","Hits /s","Uneven","Waver Hz","Waver dB"],
        item.tracks.map(t => { const x = t.texture || {}; return [x.attack_ms,x.attack_brightness_hz,x.body_brightness_hz,
            x.attack_flatness_db,x.body_flatness_db,x.hits_per_second,x.hit_unevenness,x.waver_hz,x.waver_db]; }));
    byId("details").textContent = JSON.stringify(item.tracks.map(t => t.source),null,2);
}

function stop() {
    clearInterval(cueTimer);
    queue = [];
    if (active) {
        active.onended = active.ontimeupdate = active.onloadedmetadata = null;
        active.pause();
    }
    active = null;
    byId("play").textContent = "Play";
    position = from;
    slider.value = position;
}

function play(i, start=from) {
    const remaining = queue;
    stop();
    queue = remaining;
    selected = i;
    const t = item.tracks[i];
    const player = active = byId("clip"+t.media);
    const label = masked ? (i===masked[0] ? "A" : "B") : t.label;
    statusLine.textContent = "Playing "+label;
    function finish() {
        if (queue.length) play(queue.shift());
        else if (byId("loop").checked) play(i);
        else {stop(); statusLine.textContent = "Finished "+label;}
    }
    player.onended = finish;
    function update() {
        if (active !== player || !player.readyState) return;
        position = player.currentTime;
        slider.value = position;
        byId("time").textContent = fmt(position)+" / "+fmt(player.duration)+" s";
        if (until && !player.paused && position>=until) finish();
    }
    player.ontimeupdate = update;
    // Browser timeupdate can arrive a quarter second past a short cue.
    // Wait until after the seek so a previous playhead cannot end this cue.

    const seek = () => {
        player.onloadedmetadata = null;
        slider.max = player.duration;
        player.currentTime = start < player.duration ? start : 0;
        if (until) cueTimer = setInterval(update, 20);
    };
    if (player.readyState) seek();
    else player.onloadedmetadata = seek;
    byId("play").textContent = "Pause";
    player.play().catch(error => {
        if(error.name==="AbortError") return;
        if (active===player && player.paused) {
            statusLine.textContent = "Playback unavailable. Select a track to try again.";
            stop();
        }
    });
}

function choose(i) {
    queue = [];
    play(i);
}

function mask(order) {
    masked = order;
    for (const id of ["choices","charts","sequence","shuffle","pair","note","time"]) byId(id).hidden=!!order;
    byId("blind").hidden=!order;
}

function select() {
    from = 0;
    until = 0;
    selected = 0;
    stop();
    mask(null);
    item=cases[Number(byId("pick").value)];
    byId("title").textContent = item.title;
    byId("time").textContent = "";
    statusLine.textContent = "";
    byId("note").textContent = item.note;
    byId("shuffle").disabled=item.tracks.length<2;
    byId("sequence").disabled=item.tracks.length<2;
    for (const id of ["first","second"]) {
        byId(id).replaceChildren(...item.tracks.map((t,i)=>new Option(t.label,String(i))));
    }
    byId("first").selectedIndex=item.tracks.length>2 ? 1:0;
    byId("second").selectedIndex=item.tracks.length>2 ? 2:1;
    byId("pair").hidden=item.tracks.length<2;
    byId("choices").replaceChildren(...item.tracks.map((t,i) => {
        const b=track("button",i,t.label);
        b.onclick=()=>choose(i);
        return b;
    }));
    byId("gain").textContent=item.match
        ? "Matched over "+fmt(item.match)+" s. Sound starts at "+fmt(item.origin)+" s. Plots start at onset. Each spectrum uses its own peak. Attack and body windows are "+(item.bar?"0–40 and 40–200 ms.":"0–80 and 180–550 ms.")
        : "Linked gain. Original timing. Use the same monitor level across versions.";
    const cues=byId("cues");
    cues.replaceChildren();
    if (item.cues.length) for (const [label,a,b] of [["Full",0,0],...item.cues]) {
        const button=node("button",label);
        button.onclick=()=>{
            from=a; until=b;
            for (const n of cues.children) n.setAttribute("aria-pressed",String(n===button));
            choose(selected);
        };
        cues.append(button);
    }
    showCharts();
}
function group() {
    const options=[];
    cases.forEach((c,i)=>{
        if(c.group===byId("group").value) options.push(new Option(c.title,String(i)));
    });
    byId("pick").replaceChildren(...options);
    select();
}
const version = r => r.commit + (r.dirty ? " (local changes)" : "");
byId("build").textContent=[run.command,version(run.revision),run.against && "previous " + version(run.against),...(run.skipped || [])].filter(Boolean).join(" · ");
for (const name of new Set(cases.map(c=>c.group))) byId("group").add(new Option(name,name));
byId("group").onchange=group;
byId("pick").onchange=select;
byId("first").onchange=byId("second").onchange=showCurves;
for(const [id,delta] of [["prev",-1],["next",1]]) byId(id).onclick=()=>{
    const pick=byId("pick");
    pick.selectedIndex=(pick.selectedIndex+delta+pick.length)%pick.length;
    select();
};
byId("stop").onclick=()=>{stop(); statusLine.textContent="Stopped";};
byId("play").onclick=()=>{
    if(active && !active.paused) {
        position=active.currentTime;
        active.pause();
        byId("play").textContent="Resume";
        statusLine.textContent="Paused";
    } else play(selected,position);
};
slider.oninput=()=>{
    position=Number(slider.value);
    if(active) active.currentTime=position;
};
byId("sequence").onclick=()=>{
    queue=item.tracks.slice(1).map((_,i)=>i+1);
    play(0);
};
byId("shuffle").onclick=()=>{
    stop();
    const keys=[Number(byId("first").value),Number(byId("second").value)];
    if (keys[0]===keys[1]) {statusLine.textContent="Choose two different versions."; return;}
    if(Math.random()<.5) keys.reverse();
    mask(keys);
    selected=keys[0];
    statusLine.textContent="Listen to A and B in either order.";
};
byId("a").onclick=()=>choose(masked[0]);
byId("b").onclick=()=>choose(masked[1]);
byId("reveal").onclick=()=>{
    stop();
    statusLine.textContent="A = "+item.tracks[masked[0]].label+" · B = "+item.tracks[masked[1]].label;
    mask(null);
};
group();
