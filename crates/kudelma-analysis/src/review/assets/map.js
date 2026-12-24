// No fetch or HTML interpolation. Only a deliberate action starts a clip.
"use strict";
const el = id => document.getElementById(id);
const {notes, study} = JSON.parse(el("data").textContent);
const db = n => n.toFixed(2).replace("-", "−");
const signed = n => (n > 0 ? "+" : "") + db(n);
const groups = [
    ["Violin · E string", notes.filter(n => n.family === "violin" && n.name !== "E5A")],
    ["Violin · E5 on A", notes.filter(n => n.name === "E5A")],
    ["Marimba · Rubber", notes.filter(n => n.family === "marimba")],
    ["Synthetic · Two partials", notes.filter(n => n.family === "demo")],
].filter(([, rows]) => rows.length);
let collection, note, index, channel, all, reference, hidden;
let active, points = [], physical = false;
const initialHint = el("hint").textContent;
const current = () => note.models[index];
const mic = () => note.refs[channel];
const bar = () => note.family === "marimba";
const demo = () => note.family === "demo";
const pitch = n => n.name === "E5A" ? "E5 on A" : n.name;
const refName = () => demo() ? "Target" : "Recording";
const mark = i => "#" + (i+1) + (demo() ? "" : (i===0 ? " Stock" : "") + (i===note.frozen ? " Frozen" : ""));
const controls = s => bar() ? [s.hardness+"%", "×"+s.ring] :
    demo() ? [s.start+"%", s.end+"%"] : [s.weight+"%", s.place+"%"];

function button(name, handler) {
    const b = document.createElement("button");
    b.textContent = name;
    b.onclick = handler;
    return b;
}

function stop() {
    if (active) {
        active.onended = null;
        active.pause();
        active = null;
    }
    el("status").textContent = "Stopped";
}

function play(real) {
    stop();
    reference = real;
    const label = hidden ? (real === hidden.a ? "A" : "B") : real ? refName() : mark(index);
    const audio = el("clip"+(real ? mic() : current()).clip);
    active = audio;
    audio.currentTime = 0;
    audio.onended = () => {
        active = null;
        el("status").textContent = "Finished " + label;
    };
    el("status").textContent = "Playing " + label;
    audio.play().catch(error => {
        if (error.name !== "AbortError" && active === audio) {
            stop();
            el("status").textContent = "Playback unavailable. Try another clip.";
        }
    });
    draw();
}

function select(n, i) {
    note = n;
    reference = i < 0;
    if (!reference) index = i;
    inspect();
    play(reference);
}

function distances() {
    const p = mic();
    if (p.limited) return [];
    return note.models.map((q,i) => ({q, i, d:Math.hypot(p.x-q.x, p.y-q.y)}))
        .filter(row => !row.q.limited).sort((a,b) => a.d-b.d).slice(0,3);
}

function inspect() {
    el("split").textContent = note.split;
    el("pitch").textContent = pitch(note) + " · " + mark(index);
    el("summary").textContent = (bar() ? "Hardness / ring" : demo() ? "Start / end" : "Weight / contact")
        + "   " + controls(current().settings).join(" / ");
    el("real").textContent = "▶ " + refName();
    el("render").textContent = "▶ Setting " + (index+1);
    el("aLabel").textContent = demo() ? "Target" : channel ? "Right" : "Left";
    const upper = x => x<=-45 ? "≤ −45" : db(x);
    const rows = bar() ?
        [["Attack / body", p=>signed(p.x)], ["Tail / body", p=>signed(p.y)],
         ["High · attack", p=>upper(p.attack)], ["High · body", p=>upper(p.body)]] :
        [["Attack", p=>upper(p.attack)], ["Body", p=>upper(p.body)],
         ["Change", p=>p.limited ? "–" : signed(p.y)]];
    el("metrics").replaceChildren();
    for (const [label, value] of rows) {
        const tr = el("metrics").insertRow();
        const th = document.createElement("th");
        th.textContent = label;
        tr.append(th);
        tr.insertCell().textContent = value(mic());
        tr.insertCell().textContent = value(current());
    }
    const nearest = distances();
    el("near").hidden = !nearest.length;
    el("nearest").replaceChildren(...nearest.map(({i,d}) =>
        button("#"+(i+1)+" · "+db(d), () => select(note, i))));
    el("limited").textContent = bar() ? "High-band shares stop at −45 dB. The map uses RMS levels." :
        (mic().limited || current().limited ? "Floor reached. A hollow point shows clipped values. No reliable change or distance." : "");
    for (const [i,b] of Array.from(el("grid").children).entries()) {
        b.setAttribute("aria-pressed", String(i===index));
    }
    const source = note.source;
    el("provenance").textContent = [source.credit, source.file, source.terms,
        "Pitch basis "+db(mic().pitch)+" Hz / setting "+db(current().pitch)+" Hz.",
        "RMS match over "+note.match.toFixed(3)+" s from onset. Playback gains "+signed(mic().gain_db)
        +" and "+signed(current().gain_db)+" dB. Original measurements precede playback gain."].filter(Boolean).join(" · ");
    el("identity").textContent = "SHA-256 · " + (source.sha256 || mic().sha256) + " / " + current().sha256;
}

function filter(n) {
    stop();
    all = !n;
    if (n) note = n;
    reference = false;
    inspect();
    draw();
}

function setup() {
    collection = groups[Number(el("family").value)][1];
    note = collection[0];
    index = 0;
    channel = Number(el("channel").value);
    el("microphone").hidden = demo();
    el("controls").textContent = bar() ? "Mallet hardness / ring multiplier" :
        demo() ? "Sixth harmonic · start / end amplitude" : "Bow weight / contact point from bridge";
    el("pitches").replaceChildren(button("All",()=>filter(null)),
        ...collection.map(n=>button(pitch(n),()=>filter(n))));
    el("grid").replaceChildren(...note.models.map((p,i) => {
        const b = button("",()=>select(note,i));
        const tag = document.createElement("span");
        tag.textContent = mark(i);
        b.append(tag,controls(p.settings).join(" / "));
        return b;
    }));
    el("description").textContent =
        "High-band share is power from 5.5 times the detected body fundamental to 12 kHz relative to 80 Hz–12 kHz, " +
        "with a Hann window and a −45 dB floor. " +
        (bar() ? "The map uses attack and tail RMS in dB relative to body RMS. " :
         "Positive change means a larger share in the body. The map uses floored values and excludes limited points from distances. ") +
        (demo() ? "These tones have two partials. The target is synthetic." :
         "Both microphones use the left onset and pitch boundary. Changing mic changes the recording you hear and its measurements. " +
         "Stock is the review setting. Frozen was chosen on development notes only. Distances use the current recording at this pitch. They do not measure realism or change the fit.");
    el("credit").textContent = [note.source.credit, "Audio build "+study.commit+(study.dirty?" (local changes)":""), "Local playback only"].join(" · ");
    filter(null);
}

// Draw points in measured coordinates. The numbered buttons reach coincident settings.
const plot = el("plot");
function shape(tag, attrs, text) {
    const n = document.createElementNS("http://www.w3.org/2000/svg",tag);
    for (const [key,value] of Object.entries(attrs)) n.setAttribute(key, value);
    if (text!==undefined) n.textContent = text;
    plot.append(n);
    return n;
}
function axis(values, lo, hi, count) {
    const min = Math.min(...values), max = Math.max(...values);
    const rough = Math.max(0.1,(max-min)/count);
    const scale = 10 ** Math.floor(Math.log10(rough));
    const step = scale * [1,2,2.5,5,10].find(k=>k*scale>=rough);
    const a = Math.floor(min/step), b = Math.max(a+1,Math.ceil(max/step));
    const pos = n => lo + (hi-lo) * (n/step-a)/(b-a);
    const ticks = Array.from({length:b-a+1},(_,i)=>Number(((a+i)*step).toFixed(2)));
    return {pos, ticks};
}
function draw() {
    if (hidden) return;
    const rows = all && !physical ? collection : [note];
    el("sound").setAttribute("aria-pressed",String(!physical));
    el("physical").setAttribute("aria-pressed",String(physical));
    el("pitches").firstChild.hidden = physical;
    for (const [i,b] of Array.from(el("pitches").children).entries()) {
        b.setAttribute("aria-pressed",String(all && !physical ? i===0 : collection[i-1]===note));
    }
    el("heading").textContent = physical ? pitch(note)+" · Tested settings" :
        bar() ? "Attack and decay" : "Attack and change";
    el("window").textContent = physical ? "Each number matches a setting below. Only measured pairs appear." :
        bar() ? "RMS relative to the body · 0–40 ms attack, 40–200 ms body, 450–600 ms tail" :
        "Upper-band share · 0–80 ms attack, 180–550 ms body";
    el("hint").textContent = physical ?
        "Choose a point to play it. The reference has no control settings. Use its playback button for comparison." : initialHint;
    el("reference").hidden = physical;
    el("reference").textContent = "◆ "+rows.length+" "+(demo() ? "target" : "Iowa");
    el("models").textContent = "● "+rows.length*note.models.length+" "+(demo()?"tones":"Kudelma");
    el("hover").textContent = "";
    plot.replaceChildren();
    const w=plot.clientWidth, h=plot.clientHeight;
    const l=56, r=w-22, t=26, b=h-(physical?62:48);
    points = rows.flatMap(n=>(physical ? n.models : [...n.models, n.refs[channel]]).map((p,i)=>({
        p,n,i:i===n.models.length ? -1 : i
    })));
    // Include both microphones in the scale, even while only one is shown.
    const extent = physical ? note.models : rows.flatMap(n=>[...n.refs,...n.models]);
    const horizontal = p => !physical ? p.x : bar() ? p.settings.hardness : demo() ? p.settings.start : p.settings.weight;
    const vertical = p => !physical ? p.y : bar() ? p.settings.ring : demo() ? p.settings.end : p.settings.place;
    const x = axis(extent.map(horizontal),l,r,w<440?4:7);
    const y = axis(physical ? extent.map(vertical) : [...extent.map(vertical),0],b,t,5);
    for (const k of x.ticks) {
        const u=x.pos(k);
        shape("line",{x1:u,y1:t,x2:u,y2:b,stroke:"#e6ebe9"});
        shape("text",{x:u,y:b+(physical?32:19),"text-anchor":"middle"}, k);
    }
    for (const k of y.ticks) {
        const v=y.pos(k);
        shape("line",{x1:l,y1:v,x2:r,y2:v,stroke:k===0?"#647876":"#e6ebe9","stroke-dasharray":k===0?"5 3":"none"});
        shape("text",{x:l-9,y:v+4,"text-anchor":"end"},k);
    }
    shape("text",{x:(l+r)/2,y:h-4,"text-anchor":"middle",class:"axis"},
        physical ? (bar() ? "Hardness (%)" : demo() ? "Start (%)" : "Bow weight (%)") :
        bar() ? "Attack / body (dB)" : "Attack upper-band share (dB)");
    shape("text",{transform:"translate(14 "+(b+t)/2+") rotate(-90)","text-anchor":"middle",class:"axis"},
        physical ? (bar() ? "Ring (×)" : demo() ? "End (%)" : "Contact from bridge (%)") :
        bar()?"Tail / body (dB)":"Body minus attack (dB)");
    const selected = reference && !physical ? mic() : current();
    // Highlight the compared pair even when the last action played the recording.
    if (!physical) shape("line",{x1:x.pos(current().x),y1:y.pos(current().y),
        x2:x.pos(mic().x),y2:y.pos(mic().y),stroke:"#889793","stroke-dasharray":"2 4"});
    const labels = [];
    for (const o of points) {
        const {p,n,i}=o;
        const u=o.u=x.pos(horizontal(p)), v=o.v=y.pos(vertical(p));
        const real=i<0;
        const ink=real?"#aa451a":"#006d65";
        const attr={class:"point",fill:p.limited?"white":ink,stroke:p.limited?ink:"white",
            opacity:real||i===index?1:0.65,"stroke-width":1.1};
        if (physical) {
            shape("circle",{...attr,cx:u,cy:v,r:12,opacity:1,fill:i===index?"#12383a":ink});
            shape("text",{class:"number",x:u,y:v+4,"text-anchor":"middle"},i+1);
        } else if (real) {
            shape("path",{...attr,d:"M"+u+","+(v-8)+"l8,8 -8,8 -8,-8Z"});
            const left = u>r-45;
            let top = v;
            for (const [px,py] of labels) {
                if (Math.abs(u-px)<48 && Math.abs(top-py)<16) top=py+(v>=py?17:-17);
            }
            labels.push([u,top]);
            shape("text",{x:u+(left?-11:11),y:top+4,class:"label","text-anchor":left?"end":"start"},pitch(n));
        } else {
            shape("circle",{...attr,cx:u,cy:v,r:i===index?6:4.7});
        }
    }
    const hit=points.find(o=>o.p===selected);
    shape("circle",{cx:hit.u,cy:hit.v,r:physical?15:10,fill:"none",stroke:"#162e35","stroke-width":2.5,"pointer-events":"none"});
}
function underPointer(event) {
    const box=plot.getBoundingClientRect();
    const distance = o => Math.hypot(event.clientX-box.left-o.u,event.clientY-box.top-o.v);
    const hit=points.reduce((a,b)=>distance(a)<distance(b)?a:b);
    return distance(hit)<15 ? hit : null;
}
plot.onclick = event => {
    const hit=underPointer(event);
    if (hit) select(hit.n,hit.i);
};
plot.onpointermove = event => {
    const hit=underPointer(event);
    el("hover").textContent = !hit ? "" : pitch(hit.n) + " · " +
        (hit.i<0 ? refName() : mark(hit.i) + " · " + controls(hit.p.settings).join(" / "));
};

plot.onpointerleave = () => { el("hover").textContent = ""; };
el("sound").onclick = () => { physical=false; draw(); };
el("physical").onclick = () => { physical=true; draw(); };
for (const [i,[name]] of groups.entries()) el("family").add(new Option(name,i));
el("family").onchange = setup;
el("channel").onchange = () => {
    stop();
    channel = Number(el("channel").value);
    inspect();
    draw();
};
el("real").onclick = () => play(hidden ? hidden.a : true);
el("render").onclick = () => play(hidden ? !hidden.a : false);
el("stop").onclick = stop;
el("again").onclick = () => play(reference);
el("blind").onclick = () => {
    stop();
    const previous=hidden;
    hidden=previous ? null : {a:Math.random()<0.5};
    for (const id of ["chart","comparison","near","settings","method","summary","again"])
        el(id).hidden=!!hidden;
    for (const id of ["family","channel", "pitches"]) {
        for (const n of [el(id),...el(id).children]) n.disabled=!!hidden;
    }
    el("blind").textContent = hidden ? "Reveal" : "Shuffle A/B";
    el("real").className = hidden ? "" : "ref";
    el("render").className = hidden ? "" : "primary";
    el("listening").classList.toggle("masked", !!hidden);
    if (hidden) {
        el("pitch").textContent = pitch(note) + " · Compare by ear";
        el("real").textContent="▶ A";
        el("render").textContent="▶ B";
        el("status").textContent="Listen to both, then reveal.";
    } else {
        el("status").textContent = "A = "+(previous.a ? refName() : mark(index))+
            " · B = "+(previous.a ? mark(index) : refName());
        inspect();
        draw();
    }
};
setup();
el("status").textContent="Start quietly. Select a sound to listen.";
new ResizeObserver(draw).observe(plot);
