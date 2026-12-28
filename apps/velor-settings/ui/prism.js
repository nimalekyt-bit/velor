// Six small optical objects. Keep gradient ids local to every instance.
window.Prism=(()=>{
  let serial=0;
  const pieces={
    appearance:["#a5fbff","#268ef5","#4837e9",'<path d="M7 24Q10 8 24 6L39 14 26 19 20 40Z"/><path d="M20 40 26 19 41 14Q41 34 20 40" fill="url(#b)"/><path d="M8 23 26 19 38 14 22 9Z" fill="#e1ffff" opacity=".8"/>'],
    wallpapers:["#ccfff0","#19c4b3","#1151af",'<rect x="5" y="8" width="38" height="32" rx="10"/><circle cx="31" cy="17" r="4" fill="white"/><path d="M6 31 17 18 28 31 35 25 42 32Q41 40 33 40H15Q7 40 6 31" fill="url(#b)"/><path d="M7 30 17 18 29 32" stroke="white" fill="none"/>'],
    dock:["#d0c4ff","#9161fc","#5231bb",'<path d="M7 17Q9 12 15 12H33Q39 12 41 17L45 31Q45 38 37 38H11Q3 38 3 31Z"/><rect x="5" y="24" width="38" height="12" rx="6" fill="url(#b)"/><g fill="#fff"><rect x="10" y="19" width="7" height="10" rx="3"/><rect x="20" y="14" width="8" height="15" rx="3"/><rect x="31" y="19" width="7" height="10" rx="3"/></g>'],
    animations:["#fff5ca","#ff9957","#ea4279",'<path d="M20 4C23 17 24 20 38 23 24 26 23 28 20 43 17 28 15 26 3 23 16 20 17 17 20 4Z"/><path d="M20 5 20 23 37 23Q23 21 20 5M20 42 20 23 4 23Q17 26 20 42" fill="url(#b)"/><path d="M37 3 39 10 46 12 39 14 37 20 35 14 29 12 35 10Z" fill="#fff3bd"/>'],
    display:["#b0e4ff","#5a92ff","#4052cd",'<path d="M21 32H27L29 39H35V42H13V39H19Z" fill="url(#b)"/><rect x="4" y="7" width="40" height="28" rx="7"/><path d="M7 26Q16 12 23 21T41 14V29Q41 32 36 32H12Q7 32 7 26Z" fill="url(#b)"/>'],
    system:["#f7feff","#98aec9","#4a6388",'<g stroke="url(#a)" stroke-width="5" stroke-linecap="round"><path d="M9 12H39M9 24H39M9 36H39"/></g><g fill="url(#b)"><circle cx="19" cy="12" r="5"/><circle cx="31" cy="24" r="5"/><circle cx="16" cy="36" r="5"/></g>']
  };
  const mint=["#cafffa","#56ded1","#207bb8"];
  const blue=["#e0f7ff","#64bdff","#4662df"];
  const lilac=["#f6edff","#c095ff","#6b54d4"];
  const gold=["#fff6c3","#ffc569","#ef764c"];
  Object.assign(pieces,{
    monitor:[...blue,'<rect x="3" y="6" width="42" height="30" rx="7"/><rect x="6" y="9" width="36" height="5" rx="2.5" fill="#efffff"/><path d="M7 28Q21 18 29 22T42 18V29Q42 33 36 33H11Q7 33 7 28" fill="url(#b)" opacity=".68"/><path d="M21 36H27L29 40H35V43H13V40H19Z" fill="url(#b)"/>'],
    layers:[...mint,'<rect x="2" y="5" width="32" height="25" rx="5"/><path d="M8 32H20" stroke="#a2f4ed" stroke-width="3"/><rect x="15" y="18" width="31" height="22" rx="5" fill="url(#b)" stroke="#134660" stroke-width="2"/><path d="M19 35 26 27 31 32 36 26 42 35Z" fill="#297cb6" opacity=".7"/><path d="M25 42H36" stroke="#bafffa" stroke-width="3"/>'],
    shapes:[...lilac,'<path d="M3 30 24 20 45 30 24 42Z"/><path d="M3 22 24 12 45 22 24 34Z" fill="url(#b)" stroke="#5e43a5"/><path d="M3 14 24 4 45 14 24 26Z" fill="url(#a)"/><path d="M3 14 24 4 34 9 14 20Z" fill="white" opacity=".45"/>'],
    shield:[...mint,'<path d="M24 3Q33 9 41 10V22Q41 36 24 45 7 36 7 22V10Q15 9 24 3"/><path d="M24 5V42Q39 33 39 22V12Z" fill="url(#b)" opacity=".52"/><path d="M15 23 22 30 34 16" stroke="white" stroke-width="4" fill="none"/>'],
    moon:[...lilac,'<path d="M28 4A20 20 0 1 0 44 30Q31 35 24 23 18 13 28 4"/><path d="M36 6 38 13 45 15 38 17 36 24 34 17 27 15 34 13Z" fill="url(#b)"/>'],
    sun:[...gold,'<circle cx="24" cy="24" r="12"/><path d="M24 3V7M24 41V45M3 24H7M41 24H45M9 9 12 12M36 36 39 39M9 39 12 36M36 12 39 9" stroke="#ffd48b" stroke-width="3.5" stroke-linecap="round"/>'],
    gauge:[...blue,'<path d="M6 36A21 21 0 1 1 42 36H36A15 15 0 1 0 12 36Z"/><path d="M20 27 36 14 27 32Z" fill="url(#b)"/><circle cx="23" cy="31" r="5" fill="#effaff"/>'],
    droplet:[...blue,'<path d="M24 3C19 12 8 20 8 29A16 16 0 0 0 40 29C40 20 30 11 24 3Z"/><path d="M14 27Q16 21 20 18" stroke="white" stroke-width="3" fill="none"/>'],
    waves:[...mint,'<path d="M5 20V29M14 12V36M24 5V43M34 15V33M43 20V28" stroke="url(#a)" stroke-width="5" stroke-linecap="round"/>'],
    zap:[...gold,'<path d="M26 3H38L27 20H41L12 46 20 28H7Z"/>']
  });
  Object.assign(pieces,{
    acoustic:["#affff9","#28dcbd","#0865b6",'<path d="M5 21v7m8-14v20m8-28v36m8-30v24m8-18v12m7-8v4" stroke="url(#a)" stroke-width="5" stroke-linecap="round"/><path d="M13 14v7m8-15v13m8-7v6m8 0v3" stroke="#e8ffff" stroke-opacity=".75" stroke-width="3" stroke-linecap="round"/>'],
    panes:["#eccfff","#ae74ff","#5b32cb",'<rect x="4" y="7" width="31" height="24" rx="7" transform="rotate(-9 19 19)"/><rect x="13" y="16" width="31" height="24" rx="7" fill="url(#b)"/><path d="M16 23h25" stroke="white" stroke-opacity=".7"/><circle cx="19" cy="20" r="1" fill="white"/>'],
    dial:["#ffecb9","#ff916f","#d13279",'<path d="M7 36A20 20 0 1 1 41 36L35 33A13 13 0 1 0 13 33Z"/><path d="M19 27 36 13 27 32Q18 37 19 27" fill="url(#b)"/><circle cx="23" cy="29" r="3" fill="#fff"/>'],
    lens:["#efffff","#74d9ff","#5579fc",'<path d="m31 31 11 11" stroke="url(#b)" stroke-width="7" stroke-linecap="round"/><circle cx="20" cy="20" r="16" fill="url(#a)" fill-opacity=".34" stroke="url(#a)" stroke-width="5"/><path d="M10 20Q10 10 21 10" fill="none" stroke="#fff" stroke-width="2.3" stroke-linecap="round"/>']
  });
  Object.assign(pieces,{
    melody:["#c6fff9","#5be4ff","#6c6ce2",'<path d="M13 11Q13 7 18 7L38 3Q42 2 42 7V32Q42 37 35 39C24 42 19 30 32 27L37 26V14L18 18V37Q18 42 11 44C0 46-3 34 9 31L13 30Z"/><path d="M14 11Q14 9 18 8L39 4 39 9 14 14Z" fill="url(#b)"/><ellipse cx="9" cy="36" rx="6" ry="3" transform="rotate(-20 9 36)" fill="url(#b)"/><ellipse cx="33" cy="32" rx="6" ry="3" transform="rotate(-20 33 32)" fill="url(#b)"/>'],
    veil:["#e1eaff","#9d90fe","#44439e",'<path d="M2 33Q19 1 44 10 33 11 27 28 20 43 2 33Z"/><path d="M4 34Q16 16 40 11 23 17 20 30T4 34Z" fill="url(#b)"/><path d="M12 32Q22 17 36 13" fill="none" stroke="#fff" stroke-width="1.6"/>'],
    flow:[...mint,'<path d="M2 25Q13 4 24 17T46 15Q39 36 23 25T2 25"/><path d="M2 35Q15 19 24 29T46 25Q37 46 22 36T2 35" fill="url(#b)"/>'],
    impact:["#fff3c4","#ffa461","#ec4879",'<path d="M24 3C35 11 29 19 36 19L38 12Q51 40 25 45 0 42 9 21L13 26Q20 22 24 3"/><path d="M24 17Q21 26 17 31C11 41 28 48 32 36Q34 30 24 17Z" fill="url(#b)"/>'],
    iridescent:["#fce5ff","#e975df","#5147c7",'<path d="M24 3 45 36 24 45 3 36Z"/><path d="M24 3 24 45 3 36Z" fill="url(#b)"/><path d="M4 36 24 27 44 36 24 44Z" fill="#7dd6ff" opacity=".72"/><path d="M24 3 24 27 44 36Z" fill="#ae81fc" opacity=".6"/>'],
    customSound:[...blue,'<rect x="5" y="5" width="38" height="38" rx="13"/><path d="M15 13V35M24 13V35M33 13V35" stroke="#204691" stroke-width="3.5" stroke-linecap="round"/><g fill="url(#b)"><circle cx="15" cy="27" r="4.2"/><circle cx="24" cy="18" r="4.2"/><circle cx="33" cy="24" r="4.2"/></g>']
  });
  const aliases={sparkles:"animations",prism:"appearance",tint:"droplet",bloom:"sun"};
  function row(name){
    const key=aliases[name]||name;
    return pieces[key]?icon(key):window.VELOR_ICONS[name]||icon("system");
  }
  function icon(name){
    const [light,mid,deep,shape]=pieces[name]||pieces.appearance;
    const id="optic"+serial++;
    return '<svg class="optic" aria-hidden="true" viewBox="0 0 48 48" style="--shine:'+mid+'"><defs><linearGradient id="'+id+'a" x2=".45" y2="1"><stop stop-color="'+light+'"/><stop offset=".46" stop-color="'+mid+'"/><stop offset="1" stop-color="'+deep+'"/></linearGradient><linearGradient id="'+id+'b" x2=".82" y2="1"><stop stop-color="white"/><stop offset=".52" stop-color="'+light+'"/><stop offset="1" stop-color="'+mid+'"/></linearGradient></defs><g fill="url(#'+id+'a)" stroke="#fff" stroke-opacity=".58" stroke-width=".94" stroke-linejoin="round">'+shape.replaceAll("url(#","url(#"+id)+'</g></svg>';
  }
  const shell=document.getElementById("shell");
  const reduce=matchMedia("(prefers-reduced-motion: reduce)");
  const sheen=document.querySelector(".window-lens");
  let pending=false,x=0,y=0;
  let reducedMotion=false;
  shell.addEventListener("pointermove",e=>{
    if(reduce.matches||reducedMotion||!sheen)return;
    x=e.clientX;y=e.clientY;
    if(pending)return;
    pending=true;
    requestAnimationFrame(()=>{pending=false;sheen.style.transform="translate3d("+(x-180)+"px,"+(y-180)+"px,0)";});
  },{passive:true});
  // WebView2 backdrop equivalent of liquid_bubbles.hlsl. The displacement
  // texture encodes inward normals in RG and sharp/blur weights in B.
  const solid=matchMedia("(forced-colors:active),(prefers-reduced-transparency:reduce)");
  const optics=new Map();
  // Reuse identical maps across cards and visits to the same modal size.
  const textures=new Map();
  const mapBudget=8;
  let power=1, dispersion=1;
  function lens(node,amount=56,blur=12){
    if(!node||solid.matches||optics.has(node)||!CSS.supports("backdrop-filter","url(#test)"))return;
    const id="glass"+serial++;
    const defs=document.createElementNS("http://www.w3.org/2000/svg","svg");
    defs.style.cssText="position:fixed;top:0;left:0;width:1px;height:1px;pointer-events:none;overflow:hidden";
    defs.setAttribute("aria-hidden","true");
    const bend=(src,result)=>'<feDisplacementMap in="'+src+'" in2="map" result="'+result+'" xChannelSelector="R" yChannelSelector="G"/>';
    const channel=(name,n)=>bend("SourceGraphic",name)+'<feColorMatrix in="'+name+'" values="'+[0,1,2,3].flatMap(i=>[0,1,2,3,4].map(j=>Number(i===j&&(i===n||i===3)))).join(" ")+'" result="'+name+'Only"/>';
    const add=(a,b,name)=>'<feComposite in="'+a+'" in2="'+b+'" operator="arithmetic" k2="1" k3="1" result="'+name+'"/>';
    defs.innerHTML='<defs><filter id="'+id+'" x="0%" y="0%" width="100%" height="100%" color-interpolation-filters="sRGB">'+
      '<feImage preserveAspectRatio="none" width="100%" height="100%" result="map"/>'+
      '<feGaussianBlur in="SourceGraphic" stdDeviation="'+blur+'" edgeMode="duplicate" result="soft"/>'+
      '<feColorMatrix in="soft" type="saturate" values="1.58" result="vivid"/>'+bend("vivid","body")+
      channel("red",0)+channel("green",1)+channel("blue",2)+add("redOnly","greenOnly","rg")+add("rg","blueOnly","sharp")+
      '<feColorMatrix in="map" values="0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 1 0 0" result="edge"/>'+
      '<feComposite in="sharp" in2="edge" operator="in" result="edgeLight"/>'+
      '<feComposite in="edgeLight" in2="body" operator="over"/></filter></defs>';
    document.body.append(defs);
    const canvas=document.createElement("canvas"),ctx=canvas.getContext("2d");
    let timer,signature="",disposed=false;
    function tune(){
      const v=amount*power,ca=amount*.093*dispersion;
      defs.querySelectorAll("feDisplacementMap").forEach((el,i)=>el.setAttribute("scale",[v*.65,v+ca,v,Math.max(0,v-ca)][i]));
    }
    function refresh(){
      const w=node.offsetWidth,h=node.offsetHeight;
      if(!ctx||!w||!h||disposed||!node.isConnected)return;
      const ratio=Math.min(1,Math.sqrt(1500000/(w*h)));
      const width=Math.max(1,Math.round(w*ratio)),height=Math.max(1,Math.round(h*ratio));
      const r=Math.min(parseFloat(getComputedStyle(node).borderRadius)||18,h/2,w/2);
      const key=[w,h,r,node.classList.contains("glass-edge")].join();
      if(signature===key)return;
      signature=key;
      let src=textures.get(key);
      if(!src){
        canvas.width=width;canvas.height=height;
        const data=ctx.createImageData(width,height),d=data.data;
        // Constant normal in the interior. Only evaluate distance near the edge.
        const words=new Uint32Array(d.buffer);
        words.fill(0xff098080);
        const rim=node.classList.contains("glass-edge")?13:Math.max(r*.92,18);
        for(let y=0;y<height;y++)for(let x=0;x<width;x++){
          const px=(x+.5)*w/width-w*.5,py=(y+.5)*h/height-h*.5;
          const qx=Math.abs(px)-w*.5+r,qy=Math.abs(py)-h*.5+r;
          if(qx<r-rim&&qy<r-rim)continue;
          const ax=Math.max(qx,0),ay=Math.max(qy,0),len=Math.hypot(ax,ay);
          const sd=len+Math.min(Math.max(qx,qy),0)-r;
          const t=Math.pow(Math.min(1,Math.max(0,1+sd/rim)),2.15);
          const nx=len?ax/len:Number(qx>qy),ny=len?ay/len:Number(qy>=qx);
          const k=4*(y*width+x);
          d[k]=128-Math.sign(px)*nx*127*t;d[k+1]=128-Math.sign(py)*ny*127*t;
          d[k+2]=255*(.035+.725*t);d[k+3]=255;
        }
        ctx.putImageData(data,0,0);
        src=canvas.toDataURL();
        canvas.width=canvas.height=1;
        if(textures.size===mapBudget)textures.delete(textures.keys().next().value);
        textures.set(key,src);
      }
      const filter=defs.querySelector("filter"), map=defs.querySelector("feImage");
      filter.setAttribute("filterUnits","userSpaceOnUse");
      for(const el of [map,filter]){
        el.setAttribute("x","0");el.setAttribute("y","0");
        el.setAttribute("width",w);el.setAttribute("height",h);
      }
      map.setAttributeNS("http://www.w3.org/1999/xlink","xlink:href",src);
      map.setAttribute("href",src);
      const img=new Image();
      img.onload=()=>{
        if(!disposed&&node.isConnected&&signature===key){
          node.style.backdropFilter="url(#"+id+") saturate(101%)";
        }
      };
      img.src=src;

    }
    const observer=new ResizeObserver(()=>{clearTimeout(timer);timer=setTimeout(refresh,60);});
    observer.observe(node);
    optics.set(node,{tune,dispose:()=>{
      disposed=true;clearTimeout(timer);observer.disconnect();
      node.style.removeProperty("backdrop-filter");defs.remove();optics.delete(node);
    }});
    tune();timer=setTimeout(refresh,16);
  }
  function syncGlass(cfg){
    for(const [el,entry] of optics)if(!el.isConnected)entry.dispose();
    reducedMotion=cfg.animation_preset==="reduce_motion";
    if(reducedMotion&&sheen)sheen.style.removeProperty("transform");
    document.documentElement.dataset.finish=cfg.finish||"theme";
    const next=cfg.glass_refraction??1,split=cfg.glass_chromatic??1;
    if(next!==power||split!==dispersion){power=next;dispersion=split;for(const entry of optics.values())entry.tune();}
    document.documentElement.style.setProperty("--specular",String(Math.min(2,cfg.glass_specular??1)));
    document.querySelectorAll(".style-option,.theme-card,.glass-card,.soundscape,.active-profile,.stage,.quick-glass").forEach(card=>{
      if(card.querySelector(":scope > .glass-edge"))return;
      const edge=document.createElement("span");
      edge.className="glass-edge";edge.setAttribute("aria-hidden","true");
      card.append(edge);
      const art=card.querySelector(":scope > .swatch,:scope > .tc-scene");
      if(art){
        const bevel=edge.cloneNode(false);
        bevel.classList.add("picture-lens");
        art.append(bevel);
        // Drop the GPU filter as soon as the pointer leaves the card. Otherwise
        // scrolling after inspecting the gallery recomposites every visited lens.
        card.addEventListener("pointerenter",()=>lens(bevel,18,1.1));
        card.addEventListener("pointerleave",()=>optics.get(bevel)?.dispose());
      }
    });

  }

  return {icon,row,lens,syncGlass};
})();
