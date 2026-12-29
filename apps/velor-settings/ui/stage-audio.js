import { unit, visual, surface, scenePreview } from "./effects.js";

// The envelope is shared by the studio, dock, lights and wallpaper.
export function stageAudio({ stage, capsule, getAccent, getGlowRgb, getCfg, invalidate }) {
  const audioCanvas = document.getElementById("dockAudio");
  const audioCtx = audioCanvas.getContext("2d", { alpha: true });
  let audioTarget = 0;
  let bands=Array(16).fill(0);
  let audioLevel = 0;
  let audioDirty = true;
  let lastAudio = 0;
  // Canvas strokes share the same measured envelope on the scope and dock.
  const energy=new Float32Array(4), smooth=new Float32Array(4);
  const lights=Array.from({length:3},(_,i)=>{
    const el=document.createElement("i");
    el.className="audio-reflection audio-edge-"+i;
    el.setAttribute("aria-hidden","true");
    document.getElementById("shell").append(el);
    return el;
  });
  const reduced=matchMedia("(prefers-reduced-motion: reduce)");
  let lastPacket=0,lastGain=0,phase=0,studio=null,scopeVisible=false;
  let demoStart=0,previousStyle="",idle=true;
  let audioPacket=null;
  const origin = () => unit(audioPacket?.sound_origin ?? .5);
  const spectrumTint=(cfg)=>{
    const theme=getAccent();
    const color=cfg.sound_palette==="custom"?cfg.sound_color:cfg.sound_palette==="album"&&audioPacket?.sound_album?audioPacket.sound_palette:null;
    return color?.length>=3?color.slice(0,3).map(x=>Math.round(unit(x)*255)):theme;
  };
  const scopeObserver=new IntersectionObserver(entries=>{
    for(const entry of entries)if(entry.target===studio?.canvas){scopeVisible=entry.isIntersecting;if(scopeVisible)dirty();}
  });
  function bindScope(root) {
    scopeObserver.disconnect();scopeVisible=false;demoStart=0;studio=null;
    if(!root)return;
    const canvas=root.querySelector(".signal-view");
    const button=root.querySelector(".try-audio");
    studio={root,canvas,ctx:canvas.getContext("2d"),button,base:root.querySelector(".mini-base"),
      icons:[...root.querySelectorAll(".mini-apps span")],
      tracks:[...root.querySelectorAll(".freq-track i")],numbers:[...root.querySelectorAll(".freq-track output")]};
    scopeObserver.observe(canvas);
    for(const track of studio.tracks)track.style.transition="none";
    const input=root.querySelector(".input-level i");
    if(input)input.style.transition="none";
    const pattern=[.19,.38,.65,.54,.82,.48,.72,.55,.32,.48,.69,.34,.2,.43,.56,.14];
    for(const thumb of root.querySelectorAll(".style-signal")){
      const paint=(t)=>visual(thumb.getContext("2d"),thumb.dataset.mode,pattern,[.76,.53,.61,.15],t,getGlowRgb().join(","),false);
      paint(1.5);
      const tile=thumb.closest("button");
      let raf=0;
      const stop=()=>{cancelAnimationFrame(raf);raf=0;};
      tile.addEventListener("pointerenter",()=>{
        if(reduced.matches||getCfg()?.animation_preset==="reduce_motion"||raf)return;
        const start=performance.now();
        let last=0;
        const draw=now=>{
          if(now-start>2500||reduced.matches||getCfg()?.animation_preset==="reduce_motion"||!tile.isConnected||document.hidden||window.__parked||window.__scrolling||!tile.matches(":hover")){stop();return;}
          if(now-last>=32){paint(1.5+(now-start)*.0014);last=now;}
          raf=requestAnimationFrame(draw);
        };
        raf=requestAnimationFrame(draw);
      });
      tile.addEventListener("pointerleave",stop);
    }
    for(const thumb of root.querySelectorAll(".surface-sample")){
      const mode=thumb.parentNode.dataset.surface;
      surface(thumb.getContext("2d"),mode,"silk",pattern,[.78,.63,.85,.3],1.23,"91,161,255",false,false,getCfg(),spectrumTint(getCfg()),origin());
    }
    button.onclick=()=>{
      demoStart=demoStart?0:performance.now();
      button.setAttribute("aria-pressed",String(!!demoStart));
      button.textContent=demoStart?button.dataset.stop:button.dataset.start;
      root.classList.toggle("demoing",!!demoStart);
      dirty();
    };
    dirty();
  }
  // Demo frames never enter the app's telemetry or the wallpaper signal.
  function drawAudio(now,cfg,drawDock) {
    if(!cfg)return;
    if(now-lastPacket>700 && (audioTarget>0||energy.some(Boolean))){audioTarget=0;energy.fill(0);bands.fill(0);audioDirty=true;}
    const style=cfg.spectrum_style||"crystal",mode=cfg.sound_surface||"aurora",speed=cfg.sound_tempo??1;
    const gain=cfg.spectrum_strength??1;
    const quiet=reduced.matches||cfg.animation_preset==="reduce_motion";
    if(idle&&!audioDirty&&!demoStart&&previousStyle===style+mode&&lastGain===gain)return;
    if(now-lastAudio<(quiet?78:studio&&scopeVisible?15:32)&&!audioDirty)return;
    const dt=Math.min(.1,(now-lastAudio)*.001);lastAudio=now;lastGain=gain;previousStyle=style+mode;
    // The mixer has already applied attack and release. Rising edges need
    // to land on the first frame. Smooth only the gaps between decay samples.
    const release=1-Math.exp(-dt*26);
    const smoothStep=(v,to)=>to>=v?to:v+(to-v)*release;
    audioLevel=smoothStep(audioLevel,audioTarget);
    let peak=0;
    for(let i=0;i<4;i++){
      smooth[i]=smoothStep(smooth[i],unit(energy[i]*gain));peak=Math.max(peak,smooth[i]);
    }
    idle=peak<.002&&audioLevel<.002&&audioTarget<=.001&&!energy.some(x=>x>.001);
    if(idle)smooth.fill(0);
    if(!quiet){
      phase+=dt*speed;
      if(Number.isFinite(audioPacket?.sound_phase)&&now-lastPacket<500){
        const target=audioPacket.sound_phase+(now-lastPacket)*.001*speed;
        phase=Math.abs(target-phase)>1?target:phase+(target-phase)*.28;
      }
    }
    const [bass,mid,treble,hit]=smooth;
    const light=cfg.audio_light&&!idle;
    const power=[bass*.87+hit*.22,mid*.89,treble*.95+hit*.12];
    const direction=style==="wings"?-1:1;
    const ink = spectrumTint(cfg);
    const hue = ink.join(",");
    const travel=cfg.sound_travel??1;
    for(let i=0;i<3;i++){
      const el=lights[i];
      if(el.dataset.rgb!==hue){el.dataset.rgb=hue;el.style.setProperty("--reflection",hue);}
      const v=unit(power[i]);
      el.style.opacity=light?Math.min(quiet?.42:.85,v*(quiet?.65:1.3)).toFixed(3):"0";
      if(light&&!quiet){
        const drift=Math.sin(phase*.48+i*1.93)*20*direction*travel;
        el.style.transform=i===0?"translate3d("+drift+"%,0,0) scaleY("+(1+v*.83)+")":
          i===1?"translate3d(0,"+drift+"%,0) scaleX("+(1+v*.69)+")":
          "translate3d("+(-drift)+"%,0,0) scaleY("+(1+v*.65)+")";
      }else el.style.transform="";
    }
    const meters=bands.map(v=>unit(v*gain));
    const glow=hue;
    if(drawDock||idle){
      const side=["left","right"].includes(stage.dataset.edge);
      const aw=(side?capsule.clientHeight:capsule.clientWidth)-24;
      const depth=side?capsule.clientWidth:capsule.clientHeight;
      if(aw>0&&depth>0&&(audioCanvas.width!==aw*2||audioCanvas.height!==depth*2)){
        audioCanvas.width=aw*2;audioCanvas.height=depth*2;
        audioCanvas.style.setProperty("--panel-depth",depth+"px");
        audioCanvas.style.setProperty("--vertical-length",aw+"px");
      }
      if(cfg.audio_reactive_dock&&aw>0&&!idle)surface(audioCtx,mode,style,meters,smooth,phase,glow,quiet,false,cfg,ink,origin());
      else audioCtx.clearRect(0,0,audioCanvas.width,audioCanvas.height);
      if(stage.dataset.wall==="aurora_wave")stage.style.setProperty("--sound-level",(light?peak:0).toFixed(2));
    }
    if(studio&&studio.root.isConnected){
      const {button,root,tracks,numbers,ctx}=studio;
      const elapsed=(now-demoStart)*.001;
      if(demoStart&&elapsed>=5){
        demoStart=0;button.textContent=button.dataset.start;button.setAttribute("aria-pressed","false");root.classList.remove("demoing");
      }
      if(scopeVisible||demoStart||idle){
        const vals=demoStart?meters.map((_,i)=>unit(gain*(.48+.31*Math.sin(elapsed*5+i*.6)+.18*Math.cos(i+elapsed*3)))):meters;
        const mix=demoStart?[vals[2],vals[7],vals[13],vals[0]]:smooth;
        scenePreview(studio,cfg,mode,style,vals,mix,demoStart?elapsed*speed:phase,quiet,ink,origin());
        tracks.forEach((track,i)=>{
          track.style.transform="scaleX("+unit(smooth[i])+")";
          const percent=Math.round(smooth[i]*100)+"%";
          if(numbers[i].textContent!==percent)numbers[i].textContent=percent;
        });

      }
    }
    audioDirty=false;
  }

  function packet(peak,values,mix,snapshot) {
    audioPacket=snapshot;
    lastPacket=performance.now();audioTarget=unit(peak);
    bands=values?.length===16?values.map(unit):Array(16).fill(0);
    if(mix?.length===4)energy.set(mix.map(unit));
    else energy.set([Math.max(...bands.slice(0,5)),Math.max(...bands.slice(5,11)),Math.max(...bands.slice(11)),0]);
    if(!energy.some(Boolean)&&audioTarget>0&&!bands.some(Boolean))energy[1]=audioTarget;
    // Ignore residual sub-threshold input for scheduling only. Raw values
    // are retained for the meter and an attack still bypasses smoothing.
    audioDirty=audioDirty||!idle||audioTarget>.001||energy.some(x=>x>.001);

    if (audioDirty) invalidate();
  }
  function dirty() {
    audioDirty = true;
    invalidate();
  }
  return {
    bindScope, drawAudio, dirty, packet, energy, smooth,
    get target() { return audioTarget; },
    get phase() { return phase; },
    get playing() { return !idle; },
    get animating() { return !idle || !!demoStart; },
  };
}
