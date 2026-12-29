export const unit=v=>Number.isFinite(v)?Math.max(0,Math.min(1,v)):0;
export function visual(ctx,style,levels,metrics,clock,color,reducedMotion) {
  const width=ctx.canvas.width,height=ctx.canvas.height;
  ctx.clearRect(0,0,width,height);
  const strength=metrics[0]+metrics[1]+metrics[2]+metrics[3];
  if(strength<.002)return;
  const v=Math.min(1,strength*.68);
  const beat=metrics[3];
  const thumb=ctx.canvas.classList.contains("style-signal");
  const big=height>60&&!thumb;
  const center=height*((big||thumb)?.5:.56),amp=height*((big||thumb)?.44:.36);
  const rgb="rgb("+color+")";
  const paint=ctx.createLinearGradient(0,0,width,0);
  const colors=style==="prism"?["#ff7ab6","#ffbb73","#70fcc8","#65ceff","#c88fff"]:[rgb,"#92fcde","#ebfcff","#aaadff",rgb];
  colors.forEach((color,i)=>paint.addColorStop(i/4,color));
  ctx.save();ctx.lineCap="round";ctx.lineJoin="round";ctx.strokeStyle=paint;ctx.fillStyle=paint;
  const level=i=>reducedMotion?.5:unit(levels[i]);
  const t=reducedMotion?0:clock;
  const amount=reducedMotion?.55:v;
  const alpha=.25+.75*v;
  const stroke=(a,w)=>{
    ctx.globalAlpha=alpha*a;ctx.lineWidth=w;ctx.stroke();
  };
  const shine=(a,w)=>{stroke(.09*a,w*5);stroke(.21*a,w*2.3);stroke(a,w);};
  const ease=x=>Math.sin(Math.PI*x);
  const m=width*.045,span=width-2*m;
  // Soft caustics underneath the bright front faces. Keep the highlight
  // inside each shape so there is no rectangular clipping at the edges.
  const glow=(x,y,r,c,k)=>{
    const g=ctx.createRadialGradient(x,y,0,x,y,r);
    g.addColorStop(0,c);g.addColorStop(1,"transparent");
    ctx.globalAlpha=alpha*k;ctx.fillStyle=g;ctx.fillRect(x-r,y-r,2*r,2*r);
  };
  const jewel=(x,y,r,c,k)=>{
    glow(x,y,r*2.4,c,.44*k);
    const g=ctx.createRadialGradient(x-.36*r,y-.49*r,.02*r,x,y,r);
    g.addColorStop(0,"white");g.addColorStop(.25,c);g.addColorStop(.69,"#214370");g.addColorStop(.96,c);
    ctx.fillStyle=g;ctx.globalAlpha=alpha*k;ctx.beginPath();ctx.arc(x,y,r,0,6.2832);ctx.fill();
    ctx.globalAlpha=.9*alpha*k;ctx.strokeStyle="#f6fcff";ctx.lineWidth=.8;
    ctx.beginPath();ctx.arc(x,y,.82*r,3.43,5.1);ctx.stroke();
    ctx.strokeStyle=paint;
  };
  for(let j=0;j<3;j++)glow(width*(.23+.27*j+.06*Math.sin(t+j)),center,amp*1.44,colors[1+j],.15+.12*amount);
  ctx.fillStyle=paint;
  if(style==="halo"||style==="orbit"){
    const n=style==="orbit"?3:5;
    for(let j=0;j<n;j++){
      const angle=t*(.8+j*.19)+j*2.1;
      const rx=span*(.29+.042*j);
      const ry=amp*(.14+.16*j+.28*(reducedMotion?.5:metrics[j%3]))*amount;
      ctx.beginPath();
      ctx.ellipse(width*.5,center,rx,ry,style==="orbit"?Math.sin(angle)*amp*.6/rx:0,0,Math.PI*2);
      ctx.fillStyle=paint;ctx.globalAlpha=alpha*(.07+j*.012);ctx.fill();
      shine(.8-j*.07,big?2.3:1.5);
      if(style==="orbit"){
        const dx=rx*Math.cos(angle);
        jewel(width*.5+dx,center+ry*Math.sin(angle)+dx*Math.sin(angle)*amp*.6/rx,amp*(.13+.1*(reducedMotion?.5:metrics[j])),colors[j+1],1);
      }
    }
  }else if(style==="pearls"){
    for(let i=0;i<16;i++){
      const a=level(i),x=m+span*(i+.5)/16,y=center+amp*(.2+a*.62)*Math.sin(t+i*.59);
      const r=Math.min(span/36,amp*(.09+.23*a));
      for(let j=3;j>=1;j--)glow(x-j*r*.64,y+r*.18*j,r*1.14,colors[Math.floor(i/4)],.16);
      jewel(x,y,r,colors[Math.floor(i/4)],.56+.44*a);
    }
  }else if(style==="crystal"||style==="prism"){
    const prism=style==="prism";
    for(let i=0;i<16;i++){
      const a=level(i), x=m+span*(i+.5)/16, y=center+Math.sin(t+i*.63)*amp*.19;
      const size=(.26+.62*a)*amp,side=span/34*(.72+.28*a),lean=side*.66*Math.sin(t+i*.24);
      const c=colors[Math.round(i/15*4)];
      const g=ctx.createLinearGradient(x-side,y-size,x+side,y+size);
      g.addColorStop(0,"#ffffff");g.addColorStop(.3,c);g.addColorStop(.56,prism?"#432783":"#205390");g.addColorStop(1,c);
      ctx.fillStyle=g;ctx.globalAlpha=alpha*(.7+.3*a);
      ctx.beginPath();ctx.moveTo(x-side,y);ctx.lineTo(x+lean,y-size);ctx.lineTo(x+side,y);ctx.lineTo(x-lean,y+size);ctx.closePath();ctx.fill();
      ctx.strokeStyle=c;shine(.74,1.1);
      ctx.fillStyle="white";ctx.globalAlpha=alpha*(.31+.23*Math.cos(i*.8-t));
      ctx.beginPath();ctx.moveTo(x-side,y);ctx.lineTo(x+lean,y-size);ctx.lineTo(x+side,y);ctx.lineTo(x,y+.18*size);ctx.closePath();ctx.fill();
    }
  }else{
    const count=style==="tide"?4:6;
    for(let j=0;j<count;j++){
      ctx.beginPath();
      const points=[];
      for(let i=0;i<=56;i++){
        const u=i/56,x=m+u*span;
        const index=(style==="wings"?Math.abs(2*u-1):u)*15;
        const k=Math.floor(index),f=index-k;
        const a=level(k)*(1-f)+level(Math.min(15,k+1))*f;
        const shape=style==="wings"?Math.sin(index*.48-t+j*.31)*(j%2?1:-1):
          style==="silk"?Math.sin(13*u+t+j*.46)*Math.cos(u*5-j*.18):Math.sin(9*u-t+j*.24);
        const y=center+amp*ease(u)*shape*(reducedMotion?.67:.25+.68*a+.24*metrics[j%3]+.12*beat);
        points.push(x,y);if(i===0)ctx.moveTo(x,y);else ctx.lineTo(x,y);
      }
      ctx.lineTo(m+span,center);ctx.lineTo(m,center);ctx.closePath();
      ctx.globalAlpha=alpha*(.11+.03*Math.sin(j+t));ctx.fill();
      ctx.beginPath();
      for(let i=0;i<points.length;i+=2)ctx.lineTo(points[i],points[i+1]);
      shine(.97-j*.10,big?2.6:1.65);
    }
  }
  ctx.restore();
}
// Two clips share a single physical phase. Only the preview canvas and
// individual icon transforms change during a beat, keeping text independent.
function irradiance(ctx,mode,mix,t,ink,cfg,quiet,w,h,header,origin){
  const TAU=2*Math.PI;
  const gain=Math.max(...mix);
  if(mode==="off"||gain<.001)return;
  const [lo,mid,hi,hit]=quiet?[.48,.55,.4,0]:mix;
  const travel=cfg.sound_travel??1;
  const motion=quiet?0:travel;
  const particles=cfg.sound_particles??1;
  const tint=(n,a=1)=>{
    const k=.37*Math.sin(n),b=.4*Math.cos(n);
    const rgb=ink.map((v,i)=>Math.round(Math.min(255,Math.max(0,v*.68+82+([k,-b,b-k][i])*123))));
    return "rgba("+rgb+","+unit(a)+")";
  };
  const pool=(x,y,rx,ry,c,a)=>{
    ctx.save();ctx.translate(x,y);ctx.scale(Math.max(1,rx),Math.max(1,ry));
    const gradient=ctx.createRadialGradient(0,0,0,0,0,1);
    gradient.addColorStop(0,c);gradient.addColorStop(1,"transparent");
    ctx.fillStyle=gradient;ctx.globalAlpha=unit(a*gain);ctx.fillRect(-1,-1,2,2);ctx.restore();
  };
  ctx.save();ctx.globalCompositeOperation="lighter";
  const bias=header?.5:0;
  const p=t*motion+bias;
  if(mode==="stardust"){
    pool(.48*w,.7*h,.62*w,1.2*h,tint(3),.35+lo*.25);
    const count=Math.round((header?38:65)*particles);
    for(let i=0;i<count;i++){
      const age=(p*(.17+.05*Math.cos(i))+i*.618)%1;
      const x=w*((.71*i+.06*Math.sin(p+i*4.8)+1)%1);
      const y=h*(1-age)*(header?1:1.5)-h*.22;
      const v=.5+.5*Math.sin(i*4.6+p*3),r=(.7+2.4*v)*(1+.65*hi);
      ctx.globalAlpha=unit(gain*(.25+v)*Math.sin(age*Math.PI));ctx.fillStyle=tint(i*.35);
      ctx.beginPath();ctx.arc(x,y,r,0,TAU);ctx.fill();
      if(i%7===0)pool(x,y,r*5,r*5,tint(i*.35),.38);
    }
  }else if(mode==="mercury"){
    ctx.globalCompositeOperation="source-over";
    // The same paired lobes and phase offsets as the native mercury field.
    const pitch=Math.max(2.3*h,header?w/5:w/3,40);
    for(let i=-Math.ceil(w/(2*pitch))-1;i<=Math.ceil(w/(2*pitch))+1;i++){
      const ph=p+i*2.17;
      const x=w*.5+pitch*(i-.28*Math.sin(p*.73));
      if(x < -pitch||x>w+pitch)continue;
      const xa=x+.29*h*Math.sin(ph),ya=h*(.5+.22*Math.cos(ph*1.4));
      const xb=x-.39*h*Math.sin(ph+.42),yb=h*(.5+.245*Math.sin(ph*.8));
      const ra=h*(.225+.065*lo),rb=h*(.13+.06*mid);
      const gap=Math.hypot(xa-xb,ya-yb);
      if(gap<ra+rb+h*.12){
        ctx.lineCap="round";ctx.lineWidth=Math.min(ra,rb)*1.2*unit((ra+rb+h*.12-gap)/(.15*h));
        ctx.strokeStyle=tint(i,.65);ctx.globalAlpha=.7*gain;ctx.beginPath();ctx.moveTo(xa,ya);ctx.lineTo(xb,yb);ctx.stroke();
      }
      for(const [cx,cy,r] of [[xb,yb,rb],[xa,ya,ra]]){
        const g=ctx.createLinearGradient(cx,cy-r,cx,cy+r);
        for(const [z,c] of [[0,"#ecffff"],[.22,tint(i,.75)],[.45,"#293959"],[.53,"#101829"],[.76,tint(i,.8)],[1,"#f7feff"]])g.addColorStop(z,c);
        ctx.globalAlpha=.92*gain;ctx.fillStyle=g;ctx.beginPath();ctx.arc(cx,cy,r,0,TAU);ctx.fill();
        ctx.globalAlpha=gain*.76;ctx.lineWidth=Math.max(1,r*.10);ctx.strokeStyle="#eefaff";
        ctx.beginPath();ctx.arc(cx,cy,r*.8,3.63,5.28);ctx.stroke();
        pool(cx-r*.35,cy-r*.5,r*.42,r*.29,"#ffffff",.9);
      }
    }
  }else if(mode==="echo"||mode==="water"){
    const x=mode==="echo"?origin*w:w*.5;
    pool(x,h*.5,w*.35,h*1.1,tint(2),.33+hit*.62);
    for(let i=0;i<4;i++){
      const age=(p*.53+i/4)%1;
      const radius=(.01+.83*age)*w;
      for(const dir of [-1,1]){
        const u=x+radius*dir;
        pool(u,h*.58,12+w*.05,h*.95,tint(2+i),(.67+hit*.3)*(1-age));
      }
      ctx.globalAlpha=gain*(1-age)*.68;ctx.strokeStyle=tint(i+.8);
      ctx.beginPath();ctx.arc(x,h*.42,radius,0,TAU);ctx.lineWidth=1.5+2*(1-age);ctx.stroke();
    }
  }else if(mode==="gravity"){
    for(let i=0;i<7;i++){
      const x=w*(.5+(i-3)*.132);
      const k=.5+.5*Math.cos(2.75*p-i*.82);
      pool(x,h*(1-.93*k),w*.155,h*.72,tint(i*.35),.2+.7*lo*k);
    }
  }else if(mode==="flow"||mode==="facets"){
    for(let i=0;i<4;i++){
      const x=w*(.5+.53*Math.cos(p*(.55+i*.06)+i*1.6));
      const g=ctx.createLinearGradient(x-.19*w,0,x+.19*w,h*.85);
      g.addColorStop(0,"transparent");g.addColorStop(.42,tint(i,.4));g.addColorStop(.49,tint(i,.89));g.addColorStop(.5,"#e2feff");g.addColorStop(.53,tint(i,.58));g.addColorStop(1,"transparent");
      ctx.globalAlpha=gain*(.22+.3*mid+.16*hit);ctx.fillStyle=g;ctx.fillRect(0,0,w,h);
      pool(x,h*.58,w*.15,.86*h,tint(i),.32+mid*.3);
    }
  }else{
    for(let i=0;i<6;i++){
      const x=w*(.09+i*.17+.11*Math.sin(p*.72+i*2.71));
      const y=h*(.5+.36*Math.cos(i*.85+p*.9));
      const level=[lo,mid,hi][i%3];
      pool(x,y,w*(.22+.04*level),h*(.68+.58*level),tint(i*1.18),.24+level*.39);
    }
    if(mode==="liquid"){
      for(let k=0;k<2;k++){
        const g=ctx.createLinearGradient(0,0,0,h);
        g.addColorStop(0,tint(1+k,.68));g.addColorStop(.72,"transparent");
        ctx.beginPath();ctx.moveTo(0,0);
        for(let i=0;i<=40;i++){
          const u=i/40;
          ctx.lineTo(w*u,h*(.5+.3*Math.sin(u*8.3+p*1.25+k*2)*(.3+lo*.7)+.14*Math.cos(u*13-p*.6)));
        }
        ctx.lineTo(w,0);ctx.closePath();ctx.fillStyle=g;ctx.globalAlpha=gain*(.62+.25*hit);ctx.fill();
      }
    }
  }
  ctx.restore();
}

export function scenePreview(ui,cfg,mode,style,vals,mix,t,quiet,ink,origin){
  const {ctx,canvas,icons,base}=ui;
  const w=canvas.width,h=canvas.height;
  ctx.clearRect(0,0,w,h);
  const enabled=cfg.audio_reactive_dock!==false;
  const time=quiet?0:t,rate=cfg.sound_travel??1;
  const flex=quiet||!enabled?0:(cfg.sound_deform??0)*(mix[0]*.55+mix[3]*.4);
  const zoom=1+.027*flex;
  base.style.transform="translateX(-50%) scale("+zoom+","+(1+.08*flex)+")";
  let classicReady=false;
  for(const bar of [true,false]){
    if(bar?!cfg.audio_header:!enabled)continue;
    const bw=bar?w:w*.60*zoom,bh=bar?h*.19:h*.40*(1+.08*flex);
    const x=(w-bw)/2,y=bar?0:h*.699-bh*.5;
    ctx.save();ctx.translate(x,y);
    if(!cfg.sound_spill||bar){
      ctx.beginPath();ctx.roundRect(0,0,bw,bh,bar?0:bh*.34);ctx.clip();
    }
    if(mode==="classic"){
      if(!ui.classic){ui.classic=document.createElement("canvas");ui.classic.width=800;ui.classic.height=96;}
      if(!classicReady){visual(ui.classic.getContext("2d"),style,vals,mix,time,ink.join(","),quiet);classicReady=true;}
      ctx.drawImage(ui.classic,bw*.09,bh*.08,bw*.82,bh*.85);
    }else irradiance(ctx,mode,mix,time,ink,cfg,quiet,bw,bh,bar,origin);
    ctx.restore();
  }
  for(let i=0;i<icons.length;i++){
    const v=(.5+.5*Math.cos(2.75*time*rate-i*.82));
    const lift=quiet||!enabled||!cfg.sound_icon_motion?0:v*(mix[0]+.5*mix[3])*7*(cfg.sound_bounce??1);
    const transform=lift?"translateY("+(-lift).toFixed(2)+"px)":"";
    if(icons[i].style.transform!==transform)icons[i].style.transform=transform;
  }
  const palette=ink.join(",");
  if(ui.palette!==palette){ui.root.style.setProperty("--res-palette",palette);ui.palette=palette;}

}
export function surface(ctx,mode,style,vals,mix,clock,color,quiet,move,cfg,ink,origin) {
  if(mode==="classic")return visual(ctx,style,vals,mix,clock,color,quiet);
  const w=ctx.canvas.width,h=ctx.canvas.height,t=quiet?0:clock;
  ctx.clearRect(0,0,w,h);
  if(["flow","gravity","liquid","aurora","mercury","echo","stardust"].includes(mode)){
    irradiance(ctx,mode,mix,t,ink,cfg,quiet,w,h,false,origin);return;
  }
  const thumb=w===200;
  const brightness=Math.max(...mix);
  if(mode==="off"||brightness<.002){
    if(thumb){
      ctx.beginPath();ctx.arc(w/2,h/2,15,0,Math.PI*2);
      ctx.moveTo(w/2-11,h/2+11);ctx.lineTo(w/2+11,h/2-11);
      ctx.lineWidth=3.5;ctx.strokeStyle="#cbdcf490";ctx.stroke();
    }
    return;
  }
  const [bass,mid,air,hit]=quiet?[.55,.55,.55,0]:mix;
  ctx.save();ctx.globalCompositeOperation="lighter";
  const pool=(x,y,width,height,c,opacity)=>{
    ctx.save();ctx.translate(x*w,y*h);ctx.scale(width*w,height*h);
    const g=ctx.createRadialGradient(0,0,0,0,0,1);
    g.addColorStop(0,c);g.addColorStop(.5,c+"88");g.addColorStop(1,c+"00");
    ctx.fillStyle=g;ctx.globalAlpha=unit(opacity*brightness);ctx.fillRect(-1,-1,2,2);ctx.restore();
  };
  if(mode==="water"){
    pool(.38,.52,.46,.63,"#1cb9d8",.3+mid*.4);
    pool(.79,.57,.32,.65,"#586aff",.28+air*.38);
    for(let i=0;i<3;i++){
      const x=w*(.22+i*.28),y=h*(.49+Math.sin(t*.53+i*4.4)*.13);
      for(let k=0;k<3;k++){
        const age=(t*.35+i*.47+k/3)%1;
        const radius=.02+.22*age;
        ctx.beginPath();ctx.ellipse(x,y,w*radius,h*radius*1.65,0,0,Math.PI*2);
        ctx.strokeStyle=i===2?"#b9bcff":"#8ef8ff";
        ctx.lineWidth=1+2.2*(1-age);ctx.globalAlpha=brightness*(1-age)*(.55+mix[i]*.4);
        ctx.stroke();
      }
    }
  }else if(mode==="facets"){
    const palette=["#895aff","#3c9bfc","#28dfd6","#df76ff"];
    const n=thumb?6:11;
    for(let i=-1;i<n+1;i++){
      const x=(i+.35*Math.cos(t*.73+i))/n;
      const c=palette[(i+5)%4];
      const k=(1+Math.sin(i*1.6+t*1.13))*.5;
      const tip=h*(.48+.24*Math.sin(t*.7+i*2.4));
      const g=ctx.createLinearGradient(x*w,0,(x+1/n)*w,h);
      g.addColorStop(0,c+"00");g.addColorStop(.54,c);g.addColorStop(.56,"#deffff");g.addColorStop(.58,c);g.addColorStop(1,c+"00");
      ctx.fillStyle=g;ctx.globalAlpha=brightness*(.2+.65*k+.15*hit);
      ctx.beginPath();ctx.moveTo(x*w,0);ctx.lineTo((x+1.6/n)*w,tip);
      ctx.lineTo(x*w,h);ctx.lineTo((x+.58/n)*w,tip);ctx.closePath();ctx.fill();
    }
    pool(.46,.5,.35,.56,"#237acf",.55);
  }else{
    for(let j=0;j<5;j++){
      const x=.1+.2*j+.075*Math.sin(t*.77+j*3.3);
      const y=.5+.2*Math.cos(t+j*1.46);
      const v=mix[j%3];
      pool(x,y,.27+.055*v,.48+.21*v,["#6343fd","#00b1e6","#19e9af","#5a9cfa","#a850ff"][j],.28+.52*v);
    }
    for(let j=0;j<3;j++){
      const x=.24+.25*j+.11*Math.cos(t*.52+j*2.03);
      pool(x,.52+.11*Math.sin(t+j*.75),.15,.21+.12*bass,"#89ffe4",.47+.2*hit);
    }
  }
  if(!thumb&&move&&h>60){
    for(let i=0;i<7;i++){
      const x=w*(.5+(i-3)*.082);
      const lift=quiet?0:(.5+.5*Math.cos(i*.85-t*2.3))*h*.16*(bass+hit*.5);
      ctx.beginPath();ctx.roundRect(x-21,h*.38-lift,42,42,12);
      ctx.globalAlpha=.8;ctx.lineWidth=2;ctx.strokeStyle="#dfffff";ctx.stroke();
      ctx.globalAlpha=.25;ctx.fillStyle="#8eeaff";ctx.fill();
    }
  }
  ctx.restore();
}
