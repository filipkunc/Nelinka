struct Frame {size:vec2<f32>,padding:vec2<f32>};
@group(0) @binding(0) var<uniform> frame:Frame;
@group(1) @binding(0) var art:texture_2d<f32>;
@group(1) @binding(1) var linear:sampler;
struct Water {time_kind:vec4<f32>,water:vec4<f32>,viewport:vec4<f32>,ripples:array<vec4<f32>,4>,padding:vec4<f32>};
@group(2) @binding(0) var<uniform> w:Water;
struct Out {@builtin(position) position:vec4<f32>,@location(0) local:vec2<f32>};
@vertex fn vs(@location(0) pos:vec2<f32>,@location(1) uv:vec2<f32>,@location(2) color:vec4<f32>,@location(3) origin:vec2<f32>,@location(4) ax:vec2<f32>,@location(5) ay:vec2<f32>,@location(6) uvo:vec2<f32>,@location(7) uvx:vec2<f32>,@location(8) uvy:vec2<f32>,@location(9) tint:vec4<f32>,@location(10) bend:vec4<f32>)->Out {
 let offset=bend.xy*sin(pos.x*3.14159265)*(1.-pos.y);
 let sway=normalize(ax+vec2(0.000001,0.))*sin(frame.padding.x*1.7+bend.w)*bend.z*(1.-pos.y);
 let p=origin+ax*pos.x+ay*pos.y+offset+sway;
 var o:Out;o.position=vec4(p/frame.size*vec2(2.,-2.)+vec2(-1.,1.),0.,1.);o.local=uvo+uvx*uv.x+uvy*uv.y;return o;}
fn hash(p:vec2<f32>)->f32{return fract(sin(dot(p,vec2(127.1,311.7)))*43758.5453);}
fn noise(p:vec2<f32>)->f32{let i=floor(p);let f0=fract(p);let f=f0*f0*(3.-2.*f0);return mix(mix(hash(i),hash(i+vec2(1.,0.)),f.x),mix(hash(i+vec2(0.,1.)),hash(i+vec2(1.,1.)),f.x),f.y);}
// Integer cell keys keep shared corners identical across graphics backends.
// A sine hash can amplify tiny rounding differences into visible panel seams.
fn flow_hash(cell:vec2<i32>)->f32 {
 let p=bitcast<vec2<u32>>(cell);
 var h=(p.x*0x9e3779b9u)^(p.y*0x85ebca6bu);
 h=(h^(h>>16u))*0x7feb352du;
 h=(h^(h>>15u))*0x846ca68bu;
 h=h^(h>>16u);
 return f32(h>>8u)*(1./16777216.);
}
fn flow_noise(p:vec2<f32>)->f32 {
 let cell=vec2<i32>(floor(p));let f=fract(p);
 let blend=f*f*f*(f*(f*6.-15.)+10.);
 return mix(mix(flow_hash(cell),flow_hash(cell+vec2(1,0)),blend.x),
            mix(flow_hash(cell+vec2(0,1)),flow_hash(cell+vec2(1,1)),blend.x),blend.y);
}
fn scene(p:vec2<f32>)->vec3<f32>{return textureSampleLevel(art,linear,clamp(p/w.viewport.xy,vec2(0.002),vec2(0.998)),0.).rgb;}
fn ripple(r:vec4<f32>,x:f32)->f32{let front=abs(x-r.x)-r.y*65.;return sin(front*0.23)*exp(-abs(front)*0.055)*exp(-r.y*1.2)*r.z;}
// Broad washes and broken, descending brush marks rather than periodic lines.
fn waterfall(local:vec2<f32>,screen:vec2<f32>,time:f32)->vec4<f32> {
 let x=local.x;let y=local.y;
 let down=y-time*150.;
 let wash=flow_noise(vec2(x*0.032+0.3,down*0.007));
 // A local wake splits the ribbons around the back and closes below it.
 // The ripple slots are reused only by waterfalls; pools keep their own inputs.
 let body=w.ripples[0];let strength=w.ripples[1].x;
 let delta=local-body.xy;
 let across=delta.x/max(body.z,1.);
 let below=delta.y/max(body.w,1.);
 let wake=(1.-smoothstep(0.3,1.5,abs(across)))*smoothstep(-1.9,-0.5,below)*(1.-smoothstep(0.6,3.6,below))*strength;
 let split=(across/sqrt(across*across+0.12)*13.+clamp(w.ripples[1].y*0.025,-6.,6.))*wake;
 let flow_x=x-split+(wash-0.5)*9.+sin(y*0.013-time*1.1)*1.5;
 // Bend and stagger the long brush marks with a slower wash so their tips
 // don't line up in rows. The fine pigment moves with the same falling water.
 let strokes=flow_noise(vec2(flow_x*0.105,down*0.014+(wash-0.5)*0.9));
 let fine=flow_noise(vec2(flow_x*0.29+9.2,down*0.039+wash*0.7));
 let grain=flow_hash(vec2<i32>(floor(vec2(x*1.1,down*0.9))));
 let edge=min(x,w.water.y-x)+(wash-0.5)*5.+(fine-0.5)*1.6;
 let mask=smoothstep(0.,min(7.,w.water.y*0.22),edge)*smoothstep(-1.,5.,y);
 let ribbons=smoothstep(0.32,0.78,strokes);
 let glints=smoothstep(0.60,0.83,strokes)*smoothstep(0.40,0.73,fine);
 let foot=1.-smoothstep(0.,min(38.,w.water.z*0.3),w.water.z-y);
 let foam=foot*smoothstep(0.28,0.77,fine+wash*0.2);
 let rim=(length(delta/max(body.zw,vec2(1.)))-1.)*5.;
 let shoulder=exp(-rim*rim)*(1.-smoothstep(-0.1,0.6,below))*strength;
 var color=mix(vec3(0.24,0.44,0.41),vec3(0.65,0.78,0.72),wash*0.5+ribbons*0.5);
 color=mix(color,vec3(0.88,0.92,0.83),clamp(glints*0.64+foam*0.7+shoulder*0.35,0.,0.85));
 color+=(grain-0.5)*0.035;
 // Downward-moving ribbons act as small lenses. Displacement stays in world
 // units so it scales with zoom, independently of display pixel density.
 let bend=vec2((wash-0.5)*8.+(strokes-0.5)*2.+split*0.06,(wash-0.5)*1.8+sin(down*0.075+flow_x*0.04)*0.7)*w.viewport.w;
 if w.time_kind.y>1.5 {
  let bounds=w.ripples[2];
  let border=min(local-bounds.xy,bounds.zw-local);
  let feather=smoothstep(0.,8.,min(border.x,border.y));
  // Only bend the new foreground artwork; the original sheet already tinted
  // and refracted the scenery. Fade the displacement to avoid a doubled edge.
  return vec4(scene(screen+bend*mask*feather),1.);
 }
 // Blend distortion at the irregular boundary too, avoiding a rectangular seam.
 let behind=scene(screen+bend*mask);
 let opacity=mask*(0.27+ribbons*0.22+foam*0.19+glints*0.09)*(1.-wake*0.20);
 return vec4(mix(behind,color,opacity),1.);
}
@fragment fn fs(i:Out)->@location(0) vec4<f32>{
 let local=i.local;let screen=i.position.xy/frame.padding.y;let time=w.time_kind.x;
 if w.time_kind.y>0.5 {return waterfall(local,screen,time);}

 let x=local.x+w.water.x;var wave=sin(x*0.042-time*1.8)*1.25+sin(x*0.091+time*1.1)*0.55;for(var n=0u;n<4u;n++){wave+=ripple(w.ripples[n],local.x);}let depth=local.y-wave;if depth<0.{discard;}let fade=clamp(depth/160.,0.,1.);let drift=vec2(x*0.014-time*0.20,depth*0.08+time*0.12);let n=noise(drift);let n2=noise(drift*1.8+vec2(time*0.32,4.7));let bend=vec2((n-0.5)*6.,sin(x*0.045+depth*0.09-time*2.)*1.3)*w.viewport.w;let refracted=scene(screen+bend);let reflected=scene(vec2(screen.x+bend.x*1.6,w.viewport.z-min(depth*0.55,180.)*w.viewport.w-5.+bend.y));let tint=mix(vec3(0.32,0.57,0.49),vec3(0.10,0.30,0.29),fade);var color=mix(refracted,tint,0.42+fade*0.25);color=mix(color,reflected,0.22*(1.-fade*0.7));let ribbons=sin(depth*0.34+n*4.8-time*0.9+sin(x*0.019-time*0.8));let glint=smoothstep(0.90,1.,ribbons)*smoothstep(0.32,0.72,n2);color+=vec3(0.20,0.24,0.16)*glint*(1.-fade*0.7)*0.45;let caustic=pow(max(0.,1.-abs(n+n2-1.)*7.),3.);color+=vec3(0.10,0.15,0.08)*caustic*fade*0.32;let foam=(1.-smoothstep(0.5,2.2,depth))*(0.38+0.40*noise(vec2(x*0.09-time*0.45,1.)));let bank=exp(-min(local.x,w.water.y-local.x)*0.18)*exp(-depth*0.045);color=mix(color,vec3(0.77,0.84,0.63),clamp(foam+bank*0.25,0.,0.8));return vec4(color,1.);
}
