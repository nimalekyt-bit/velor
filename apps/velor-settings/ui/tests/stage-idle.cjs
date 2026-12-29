const fs=require("fs"), path=require("path"), assert=require("node:assert/strict");
// Run with Node and Playwright Chromium. This fixture never writes profile data.
const ui = path.resolve(__dirname, "..");
const assets = path.resolve(ui, "../../../assets");
const playwright = require("playwright-core");
(async()=>{
 const browser=await playwright.chromium.launch({headless:true});
 try{
    const i18n=Object.fromEntries([...fs.readFileSync(path.join(assets,"locales","ru.ftl"),"utf8").matchAll(/^([\w-]+)\s*=\s*(.+)$/gm)].map(m=>m.slice(1)));
    const config={icon_size_dip:48,icon_spacing_dip:8,dock_opacity:1,dock_blur:1,dock_corner_radius:0,glow_intensity:1,glow_speed:1,position:"bottom",live_wallpaper_bloom:1,live_wallpaper_intensity:1,magnification_radius_dip:60,magnification_scale:1.35,pinned_apps:[],auto_profiles:{},live_wallpaper_speed:1,display:{},game_guard:{},waves_color:[.7,.5,.3],sound_color:[1,1,1],glow_custom_color:[1,1,1],dock_tint_color:[1,1,1],spectrum_mix:[1,1,1,1]};
    Object.assign(config,{active_theme:"liquid_glass_dark",live_wallpaper_mode:"glass_rain",animation_preset:"mac_os",audio_reactive_dock:true,sound_icon_motion:true,live_wallpaper_audio:true});
    const init={i18n,config,themes:[{id:config.active_theme,name:"Liquid Glass Dark",accent:[.4,.6,.8],tint:[.2,.3,.4,.5]}],app_icons:[],wallpapers:[]};
    const p=await browser.newPage({viewport:{width:1040,height:720}});
    p.setDefaultTimeout(5000);
    const errors=[]; p.on("pageerror",err=>{errors.push(err.stack);console.error(err.stack)});
    let scenes=0, previousTime=0, maxStep=0;
    await p.route("**/*",route=>{
       let n=new URL(route.request().url()).pathname.slice(1);
       if(n==="scene.rgba"){
         const tick = Number(new URL(route.request().url()).search.slice(1).split(",")[1]);
         scenes++;
         maxStep = Math.max(maxStep, tick - previousTime);
         previousTime = tick;
         return route.fulfill({body:Buffer.alloc(640*256*4),contentType:'application/octet-stream'});
       }
       if(n==="assets/logo.png")n="assets/branding/velor-icon.png";
       if(n==="assets/sonoma.jpg")n="assets/wallpapers/sonoma_horizon.jpg";
       const f=n.startsWith("assets/")?path.join(assets,n.slice(7)):path.join(ui,n);
       return fs.existsSync(f)?route.fulfill({path:f}):route.abort();
    });
    await p.addInitScript(obj=>{
      window.__VELOR_INIT__=obj;window.__VELOR_GLASS__=true;
      window.framesCount=0; window.requests=[]; window.testSound=0;
      const rq=window.requestAnimationFrame;
      window.requestAnimationFrame=cb=>rq(now=>{window.framesCount++;cb(now)});
      window.ipc={postMessage:raw=>{
        const m=JSON.parse(raw);requests.push(m.cmd);
        if(m.cmd==="get_stats"||m.cmd==="ready")setTimeout(()=>window.__velorStats({audio_peak:window.testSound,audio_energy:[window.testSound,.5*window.testSound,0,0]}),1);
        if(m.cmd==="save"){window.lastSave=m;setTimeout(()=>window.__velorToast(),1);}
      }};
    },init);
    await p.goto("http://velor.localhost/index.html");
    const counts=async()=>[scenes,...await p.evaluate(()=>[framesCount, requests.filter(x=>x==="get_stats").length])];
    const sleep=n=>p.waitForTimeout(n);
    await p.waitForFunction(() => window.requests.includes("ready"));
    await sleep(450);
    const before=await counts();await sleep(380);const after=await counts(); console.log({before,after});assert.deepEqual(before.slice(0,2),after.slice(0,2));assert.ok(scenes>=1);
    await p.mouse.move(430,240);await sleep(250); const motion=await counts();console.log({motion}); assert.ok(motion[0]>before[0]);
    await sleep(1710);const rest=await counts();await sleep(200);assert.deepEqual(rest.slice(0,2),(await counts()).slice(0,2));
    await p.evaluate(()=>window.testSound=.91);await sleep(410);
    const playing=await counts();console.log({rest,playing});assert.ok(playing[0]>rest[0]);assert.ok(maxStep<.18,"scene timeline jumped on resume");
    await p.evaluate(()=>{window.__parked=true;window.dispatchEvent(new Event("velor-park"))});await sleep(110);const park=await counts();await sleep(300);assert.deepEqual(park,await counts());
    await p.evaluate(()=>{window.testSound=0;window.__parked=false;window.dispatchEvent(new Event("velor-reopen"))});await sleep(180);assert.ok((await counts())[2]>park[2]);
    await p.locator('.style-option').first().click();await sleep(240);await p.locator('#undo').click();await sleep(240);
    assert.equal(await p.locator(".style-option[aria-pressed=true]").getAttribute("data-scene"),"glass_rain");
    await p.locator("#themePicker").click();await p.locator("#themePicker").click();
    for(const tab of ["wallpapers","dock","animations","display","system","appearance"]){
      await p.locator('.nav-item[data-tab="'+tab+'"]').click();await sleep(70);
      assert.ok(await p.locator("#tabBody").evaluate(b=>b.childElementCount),tab);
      if(tab==="dock"){
        const bar=p.getByRole("group",{name:i18n["settings-wheel-bar"]});
        const pill=p.getByRole("group",{name:i18n["settings-wheel-pill"]});
        const selected=group=>group.locator('[aria-pressed="true"]').textContent();
        assert.equal(await selected(bar),i18n["settings-wheel-volume"]);
        assert.equal(await selected(pill),i18n["settings-wheel-track"]);
        await bar.getByText(i18n["settings-wheel-desktops"],{exact:true}).click();
        await p.waitForFunction(()=>window.lastSave?.config.top_bar_wheel==="desktops");
        assert.deepEqual(await p.evaluate(()=>window.lastSave.keys),["top_bar_wheel"]);
        await pill.getByText(i18n["settings-wheel-off"],{exact:true}).click();
        await p.waitForFunction(()=>window.lastSave?.config.island_wheel==="off");
        assert.deepEqual(await p.evaluate(()=>window.lastSave.keys),["island_wheel"]);
        assert.equal(await selected(bar),i18n["settings-wheel-desktops"]);
        assert.equal(await selected(pill),i18n["settings-wheel-off"]);
        for (const [label,key] of [["settings-clipboard","clipboard_history"],["settings-sources","island_sources"]]){
          const button=p.getByRole("switch",{name:i18n[label], exact:true});
          assert.equal(await button.getAttribute("aria-checked"),"false");
          for(const value of [true,false]){
            await button.click();
            await p.waitForFunction(([k,v])=>window.lastSave?.config[k]===v,[key,value]);
            assert.deepEqual(await p.evaluate(()=>window.lastSave.keys),[key]);
          }
        }
      }
      if(tab==="animations"){await p.locator(".try-audio").click();await sleep(260);await p.locator(".try-audio").click()}
    }
    await p.keyboard.press("Control+k");await p.keyboard.type("glow");await p.keyboard.press("Enter");await sleep(290);
    assert.equal(await p.locator("#content").getAttribute("data-tab"),"animations");
    await p.evaluate(()=>window.__velorHydrate(window.__VELOR_INIT__));
    await sleep(140);
    assert.deepEqual(errors,[]);
 }finally{await browser.close()}
})().catch(err=>{console.error(err);process.exitCode=1});
